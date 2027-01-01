use super::*;
use crate::ledger;
use crate::model::Actor;
use crate::model::Status;
use crate::models::event::Event;
use aidp_core::domain_error::DomainError;
use aidp_core::Format;
#[path = "test_support.rs"]
#[allow(clippy::duplicate_mod)]
mod test_support;

use aidp_testkit::temp_workspace::TempWorkspace;
use test_support::{seed_exact, ticket as shared_ticket, SEED_BODY};

const SERVICE_A: &str = "svc";
const KEY: &str = "LOC-1";
const SQLITE_CLOCK_TICK: std::time::Duration = std::time::Duration::from_millis(32);

fn finished(key: &str) -> Ticket {
    let mut ticket = shared_ticket(key, Source::Local);
    ticket.service = SERVICE_A.to_string();
    ticket.status = Status::Done;
    ticket
}

fn event_of(key: &str) -> Event {
    Event {
        ts: chrono::Utc::now(),
        key: key.to_string(),
        from: Some(Status::InReview),
        to: Status::Done,
        actor: Actor::Cli,
        reason: None,
        session_id: None,
    }
}

#[test]
fn an_archived_ticket_loads_with_its_body_and_journal_and_is_not_listed() {
    let workspace = TempWorkspace::new("archived-loads");
    let store = TicketStore::open(workspace.path()).unwrap();
    seed_exact(&store, &finished(KEY), true);
    ledger::append(workspace.path(), &event_of(KEY));

    let (ticket, body, _) = store.get(KEY).unwrap();

    assert_eq!(ticket.status, Status::Done);
    assert_eq!(body, SEED_BODY);
    assert_eq!(ledger::read(workspace.path(), Some(KEY), 10).len(), 1);
    assert!(store.list(&ListFilter::default()).unwrap().is_empty());
    assert_eq!(
        store
            .list(&ListFilter {
                archived: true,
                ..Default::default()
            })
            .unwrap()
            .len(),
        1
    );
}

const CUTOFF_MS: i64 = 1_700_000_000_000;
const AGE_MS: i64 = 1_000_000;
const EXPLAIN: &str = "EXPLAIN QUERY PLAN ";

fn set_archive_instant(store: &TicketStore, key: &str, at_ms: i64) {
    store
        .database()
        .write(|transaction| {
            transaction.execute(
                "UPDATE tickets SET archived_at_ms = ?2 WHERE key = ?1",
                rusqlite::params![key, at_ms],
            )?;
            Ok(())
        })
        .unwrap();
}

fn archive_instant(store: &TicketStore, key: &str) -> i64 {
    store
        .database()
        .read(|connection| {
            Ok(connection.query_row(
                "SELECT archived_at_ms FROM tickets WHERE key = ?1",
                [key],
                |row| row.get(0),
            )?)
        })
        .unwrap()
}

fn cold_rows(store: &TicketStore) -> i64 {
    store
        .database()
        .read(|connection| {
            Ok(connection.query_row("SELECT COUNT(*) FROM ticket_cold", [], |row| row.get(0))?)
        })
        .unwrap()
}

fn purge(store: &TicketStore, limit: usize) -> usize {
    crate::ticket_purge::purge_details(store.database(), CUTOFF_MS, limit).unwrap()
}

fn seeded_store(name: &str) -> (TempWorkspace, TicketStore) {
    let workspace = TempWorkspace::new(name);
    let store = TicketStore::open(workspace.path()).unwrap();
    for key in ["LOC-1", "LOC-2", "LOC-3"] {
        seed_exact(&store, &finished(key), true);
        ledger::append(workspace.path(), &event_of(key));
    }
    set_archive_instant(&store, "LOC-1", CUTOFF_MS - 2 * AGE_MS);
    set_archive_instant(&store, "LOC-2", CUTOFF_MS - AGE_MS);
    set_archive_instant(&store, "LOC-3", CUTOFF_MS + AGE_MS);
    (workspace, store)
}

#[test]
fn archiving_stamps_the_instant_and_reopening_clears_it() {
    let workspace = TempWorkspace::new("archived-at");
    let store = TicketStore::open(workspace.path()).unwrap();
    let mut old = finished(KEY);
    old.updated = chrono::Utc::now() - chrono::Duration::days(400);
    seed_exact(&store, &old, false);
    assert_eq!(archive_instant(&store, KEY), 0);
    let before = chrono::Utc::now().timestamp_millis();
    std::thread::sleep(SQLITE_CLOCK_TICK);

    assert_eq!(store.archive_sweep().unwrap(), 1);

    assert!(archive_instant(&store, KEY) >= before);
    seed_exact(&store, &finished("LOC-9"), true);
    assert!(archive_instant(&store, "LOC-9") >= before);
    let (mut ticket, body, extra) = store.get(KEY).unwrap();
    ticket.status = Status::Todo;
    store.save(&mut ticket, &body, &extra).unwrap();
    assert_eq!(archive_instant(&store, KEY), 0);
}

#[test]
fn only_old_archived_final_tickets_lose_their_detail_oldest_first_within_the_batch() {
    let (workspace, store) = seeded_store("purge-selection");
    seed_exact(&store, &finished("LOC-4"), false);
    set_archive_instant(&store, "LOC-4", CUTOFF_MS - AGE_MS);
    let mut running = finished("LOC-5");
    running.status = Status::InProgress;
    seed_exact(&store, &running, true);
    set_archive_instant(&store, "LOC-5", CUTOFF_MS - AGE_MS);
    seed_exact(&store, &finished("LOC-6"), true);
    set_archive_instant(&store, "LOC-6", 0);

    assert_eq!(purge(&store, 1), 1);
    assert!(store.detail_purged("LOC-1").unwrap());
    assert!(!store.detail_purged("LOC-2").unwrap());
    assert_eq!(purge(&store, 10), 1);
    assert_eq!(purge(&store, 10), 0);

    for kept in ["LOC-3", "LOC-4", "LOC-5", "LOC-6"] {
        assert!(!store.detail_purged(kept).unwrap(), "{kept}");
        assert_eq!(store.get(kept).unwrap().1, SEED_BODY, "{kept}");
    }
    assert_eq!(ledger::read(workspace.path(), Some("LOC-3"), 10).len(), 1);
    assert_eq!(cold_rows(&store), 4);
}

#[test]
fn a_purged_ticket_keeps_its_summary_and_loses_its_body_and_journal() {
    let (workspace, store) = seeded_store("purge-effect");
    purge(&store, 10);

    let (ticket, body, extra) = store.get("LOC-1").unwrap();

    assert_eq!(
        (ticket.summary.as_str(), ticket.status),
        ("LOC-1", Status::Done)
    );
    assert!(body.is_empty() && extra.is_empty());
    assert!(ledger::read(workspace.path(), Some("LOC-1"), 10).is_empty());
    assert!(store.detail_purged("LOC-1").unwrap());
    assert_eq!(
        store
            .list(&ListFilter {
                archived: true,
                ..Default::default()
            })
            .unwrap()
            .len(),
        3
    );
    assert_eq!(ledger::read(workspace.path(), Some("LOC-3"), 10).len(), 1);
}

#[test]
fn a_purged_ticket_refuses_a_body_a_reopening_and_never_regrows_a_cold_row() {
    let (_workspace, store) = seeded_store("purge-refusals");
    purge(&store, 10);
    let cold_before = cold_rows(&store);

    store
        .update("LOC-1", |ticket, _, _| {
            ticket.labels.push("seen".to_string());
            Ok(())
        })
        .unwrap();
    assert_eq!(cold_rows(&store), cold_before);
    assert_eq!(store.get("LOC-1").unwrap().0.labels, ["seen"]);

    let body_refused = store.update("LOC-1", |_, body, _| {
        body.push_str("new text");
        Ok(())
    });
    let reopened = store.update("LOC-1", |ticket, _, _| {
        ticket.status = Status::Todo;
        Ok(())
    });

    for refused in [body_refused, reopened] {
        let error = refused.unwrap_err();
        assert!(matches!(
            error.downcast_ref::<DomainError>(),
            Some(DomainError::Conflict(message)) if message.contains("purged")
        ));
    }
    assert!(store.detail_purged("LOC-1").unwrap());
    assert_eq!(store.get("LOC-1").unwrap().0.status, Status::Done);
    assert_eq!(cold_rows(&store), cold_before);
}

#[test]
fn the_purge_query_is_served_by_the_partial_index() {
    let workspace = TempWorkspace::new("purge-plan");
    let store = TicketStore::open(workspace.path()).unwrap();
    let plan: String = store
        .database()
        .read(|connection| {
            let mut statement = connection.prepare(&format!(
                "{EXPLAIN}{}",
                crate::models::constants::sql::SELECT_PURGEABLE_TICKETS
            ))?;
            let rows = statement.query_map(rusqlite::params![CUTOFF_MS, 10], |row| {
                row.get::<_, String>(3)
            })?;
            Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?.join(" | "))
        })
        .unwrap();
    assert!(plan.contains("USING INDEX tickets_purgeable"), "{plan}");
    assert!(!plan.contains("USE TEMP B-TREE"), "{plan}");
}

#[test]
fn the_cli_shows_a_purged_ticket_as_json_with_the_marker_and_refuses_its_text() {
    let (workspace, store) = seeded_store("purge-cli");
    purge(&store, 10);
    let _ = workspace;

    let shown = crate::cli::show(&store, "LOC-1", Format::JsonCompact).unwrap();
    let value: serde_json::Value = serde_json::from_str(&shown).unwrap();
    assert_eq!(value["ticket"]["detailPurged"], true);
    assert_eq!(value["body"], "");
    let live = crate::cli::show(&store, "LOC-3", Format::JsonCompact).unwrap();
    let live: serde_json::Value = serde_json::from_str(&live).unwrap();
    assert!(live["ticket"].get("detailPurged").is_none());

    for refused in [
        crate::cli::show(&store, "LOC-1", Format::Text),
        crate::cli::render(&store, "LOC-1"),
    ] {
        assert!(matches!(
            refused.unwrap_err().downcast_ref::<DomainError>(),
            Some(DomainError::Conflict(_))
        ));
    }
    assert_eq!(crate::cli::render(&store, "LOC-3").unwrap(), SEED_BODY);
}
