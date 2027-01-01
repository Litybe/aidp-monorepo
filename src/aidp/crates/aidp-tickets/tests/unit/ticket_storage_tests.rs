use super::*;
use crate::model::{IssueType, Pr, Priority, Status};
#[path = "test_support.rs"]
#[allow(clippy::duplicate_mod)]
mod test_support;

use aidp_testkit::temp_workspace::TempWorkspace;
use test_support::{seed_exact, ticket as shared_ticket};

const SERVICE_A: &str = "svc";
const BODY_BYTES: usize = 20_000;
const STATUS_EDITS: usize = 10;
const NOOP_EDITS: usize = 10;
const PR_NUMBER: u64 = 77;
const STORAGE_PROBE_SQL: &str = "CREATE TEMP TABLE storage_log (tbl TEXT NOT NULL, row_bytes INTEGER NOT NULL); \
CREATE TEMP TRIGGER storage_tickets_insert AFTER INSERT ON main.tickets BEGIN INSERT INTO storage_log VALUES ('tickets', length(CAST(new.data AS BLOB))); END; \
CREATE TEMP TRIGGER storage_tickets_update AFTER UPDATE ON main.tickets BEGIN INSERT INTO storage_log VALUES ('tickets', length(CAST(new.data AS BLOB))); END; \
CREATE TEMP TRIGGER storage_cold_insert AFTER INSERT ON main.ticket_cold BEGIN INSERT INTO storage_log VALUES ('ticket_cold', length(CAST(new.body AS BLOB)) + length(CAST(new.extra AS BLOB))); END; \
CREATE TEMP TRIGGER storage_cold_update AFTER UPDATE ON main.ticket_cold BEGIN INSERT INTO storage_log VALUES ('ticket_cold', length(CAST(new.body AS BLOB)) + length(CAST(new.extra AS BLOB))); END;";
const STORAGE_REPORT_SQL: &str =
    "SELECT tbl, count(*), sum(row_bytes) FROM storage_log GROUP BY tbl ORDER BY tbl";

fn local(key: &str) -> Ticket {
    let mut ticket = shared_ticket(key, Source::Local);
    ticket.service = SERVICE_A.to_string();
    ticket
}

fn keys(tickets: &[Ticket]) -> Vec<String> {
    tickets.iter().map(|ticket| ticket.key.clone()).collect()
}

fn extra_keys() -> serde_yaml::Mapping {
    serde_yaml::from_str("custom: value\nother: 2\n").unwrap()
}

#[test]
fn a_ticket_edit_reports_what_it_writes_to_the_ticket_tables() {
    let workspace = TempWorkspace::new("ticket-storage-report");
    let store = TicketStore::open(workspace.path()).unwrap();
    let mut ticket = local("LOC-1");
    store
        .save(&mut ticket, &"b".repeat(BODY_BYTES), &extra_keys())
        .unwrap();
    store
        .database()
        .write(|transaction| Ok(transaction.execute_batch(STORAGE_PROBE_SQL)?))
        .unwrap();
    let transactions_before = store.database().io_counts().1;

    for edit in 0..STATUS_EDITS {
        store
            .update("LOC-1", |ticket, _, _| {
                ticket.status = if edit % 2 == 0 {
                    Status::Queued
                } else {
                    Status::Todo
                };
                Ok(())
            })
            .unwrap();
    }
    for _ in 0..NOOP_EDITS {
        store.update("LOC-1", |_, _, _| Ok(())).unwrap();
    }

    let transactions = store.database().io_counts().1 - transactions_before;
    let rows: Vec<(String, i64, i64)> = store
        .database()
        .read_writer(|connection| {
            let mut statement = connection.prepare(STORAGE_REPORT_SQL)?;
            let rows = statement
                .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(rows)
        })
        .unwrap();
    println!("ticket storage: {transactions} write transactions");
    for (table, writes, bytes) in &rows {
        println!("ticket storage: {table}: {writes} row writes, {bytes} bytes");
    }
    assert_eq!(
        rows.iter().find(|row| row.0 == "tickets").unwrap().1 as usize,
        STATUS_EDITS
    );
    let (_, body, extra) = store.get("LOC-1").unwrap();
    assert_eq!(body.len(), BODY_BYTES);
    assert_eq!(extra, extra_keys());
}

#[test]
fn body_and_extra_survive_edits_that_do_not_touch_them() {
    let workspace = TempWorkspace::new("ticket-body-survives");
    let store = TicketStore::open(workspace.path()).unwrap();
    let mut ticket = local("LOC-1");
    store.save(&mut ticket, "first", &extra_keys()).unwrap();
    store
        .update("LOC-1", |ticket, _, _| {
            ticket.status = Status::Queued;
            Ok(())
        })
        .unwrap();
    let (stored, body, extra) = store.get("LOC-1").unwrap();
    assert_eq!((stored.status, body.as_str()), (Status::Queued, "first"));
    assert_eq!(extra, extra_keys());

    store
        .update("LOC-1", |_, body, extra| {
            body.push_str(" second");
            extra.clear();
            Ok(())
        })
        .unwrap();
    let (_, body, extra) = store.get("LOC-1").unwrap();
    assert_eq!(body, "first second");
    assert!(extra.is_empty());
}

#[test]
fn listing_keeps_the_dequeue_order_and_every_filter() {
    let workspace = TempWorkspace::new("ticket-list-order");
    let store = TicketStore::open(workspace.path()).unwrap();
    let mut low = local("LOC-1");
    low.priority = Priority::Low;
    let mut manual = local("LOC-2");
    manual.autopilot.manual_priority = Some(true);
    manual.priority = Priority::Low;
    let mut high = local("LOC-3");
    high.priority = Priority::High;
    let mut done = local("LOC-4");
    done.status = Status::Done;
    for ticket in [&low, &manual, &high, &done] {
        seed_exact(&store, ticket, false);
    }
    seed_exact(&store, &local("LOC-5"), true);

    assert_eq!(
        keys(&store.list(&ListFilter::default()).unwrap()),
        ["LOC-2", "LOC-3", "LOC-4", "LOC-1"]
    );
    assert_eq!(
        keys(&store.list_live(&ListFilter::default()).unwrap()),
        ["LOC-2", "LOC-3", "LOC-1"]
    );
    let archived = ListFilter {
        archived: true,
        ..ListFilter::default()
    };
    assert_eq!(store.list(&archived).unwrap().len(), 5);
    let only_done = ListFilter {
        status: vec![Status::Done],
        ..ListFilter::default()
    };
    assert_eq!(keys(&store.list(&only_done).unwrap()), ["LOC-4"]);
}

#[test]
fn bug_keys_and_pr_lookup_read_only_live_matching_tickets() {
    let workspace = TempWorkspace::new("ticket-bug-pr");
    let store = TicketStore::open(workspace.path()).unwrap();
    let mut bug = local("LOC-1");
    bug.r#type = IssueType::Bug;
    let mut archived_bug = local("LOC-2");
    archived_bug.r#type = IssueType::Bug;
    let mut with_pr = local("LOC-3");
    with_pr.autopilot.pr = Some(Pr {
        url: String::new(),
        number: Some(PR_NUMBER),
        state: None,
        commented: false,
    });
    let mut archived_pr = with_pr.clone();
    archived_pr.key = "LOC-4".to_string();
    seed_exact(&store, &bug, false);
    seed_exact(&store, &archived_bug, true);
    seed_exact(&store, &with_pr, false);
    seed_exact(&store, &archived_pr, true);

    assert_eq!(
        store.bug_keys().unwrap(),
        ["LOC-1".to_string()].into_iter().collect()
    );
    let found = store.find_by_pr("SVC", PR_NUMBER).unwrap().unwrap();
    assert_eq!(found.key, "LOC-3");
    assert!(store.find_by_pr("other", PR_NUMBER).unwrap().is_none());
    assert!(store
        .find_by_pr(SERVICE_A, PR_NUMBER + 1)
        .unwrap()
        .is_none());
}
