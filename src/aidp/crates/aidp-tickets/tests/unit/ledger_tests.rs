use super::*;
use crate::model::{Actor, Status};
use aidp_testkit::temp_workspace::TempWorkspace;
use chrono::Utc;

fn event(key: &str, to: Status) -> Event {
    Event {
        ts: Utc::now(),
        key: key.to_string(),
        from: Some(Status::Todo),
        to,
        actor: Actor::Cli,
        reason: None,
        session_id: None,
    }
}

#[test]
fn append_then_read_round_trip() {
    let workspace = TempWorkspace::new("ledger-roundtrip");
    let mut written = event("LOC-1", Status::Queued);
    written.reason = Some("because".to_string());
    written.session_id = Some("s-1".to_string());
    written.ts = DateTime::from_timestamp_millis(1_700_000_000_123).unwrap();
    append(workspace.path(), &written);

    assert_eq!(read(workspace.path(), None, 10), [written]);
}

#[test]
fn a_creation_event_has_no_previous_status() {
    let workspace = TempWorkspace::new("ledger-creation");
    let mut created = event("LOC-1", Status::Todo);
    created.from = None;
    append(workspace.path(), &created);

    assert_eq!(read(workspace.path(), None, 10)[0].from, None);
}

#[test]
fn read_filters_by_key_and_keeps_chronological_order() {
    let workspace = TempWorkspace::new("ledger-filter");
    let vault = workspace.path();
    append(vault, &event("LOC-1", Status::Queued));
    append(vault, &event("LOC-2", Status::Queued));
    append(vault, &event("LOC-1", Status::InProgress));

    let events = read(vault, Some("LOC-1"), 10);

    assert_eq!(events.len(), 2);
    assert_eq!(events[0].to, Status::Queued);
    assert_eq!(events[1].to, Status::InProgress);
}

#[test]
fn read_honours_limit_and_returns_the_most_recent() {
    let workspace = TempWorkspace::new("ledger-limit");
    for index in 0..5 {
        append(
            workspace.path(),
            &event(&format!("LOC-{index}"), Status::Queued),
        );
    }

    let events = read(workspace.path(), None, 2);

    assert_eq!(events.len(), 2);
    assert_eq!(events[0].key, "LOC-3");
    assert_eq!(events[1].key, "LOC-4");
    assert!(read(workspace.path(), None, 0).is_empty());
}

#[test]
fn many_events_stay_cheap_to_read_back() {
    let workspace = TempWorkspace::new("ledger-large");
    let state = crate::state_access::ready(workspace.path()).unwrap();
    state
        .database
        .write(|transaction| {
            for index in 0..20_000 {
                insert(transaction, &event(&format!("LOC-{index}"), Status::Queued))?;
            }
            Ok(())
        })
        .unwrap();

    let events = read(workspace.path(), None, 3);

    assert_eq!(events[2].key, "LOC-19999");
}

#[test]
fn an_event_inserted_late_with_an_older_instant_is_not_the_newest() {
    let workspace = TempWorkspace::new("ledger-late-insert");
    let vault = workspace.path();
    let mut newer = event("LOC-1", Status::InProgress);
    newer.ts = DateTime::from_timestamp_millis(2_000).unwrap();
    let mut older = event("LOC-1", Status::Queued);
    older.ts = DateTime::from_timestamp_millis(1_000).unwrap();
    append(vault, &newer);
    append(vault, &older);

    let latest = read(vault, Some("LOC-1"), 1);
    assert_eq!(latest, [newer.clone()]);
    assert_eq!(read(vault, None, 10), [older, newer]);
}

#[test]
fn a_new_event_carries_a_reason_and_a_session_only_when_given() {
    let bare = Event::new("LOC-1", None, Status::Todo, Actor::Cli);
    assert_eq!((bare.reason.clone(), bare.session_id.clone()), (None, None));

    let full = bare
        .clone()
        .with_reason("started".to_string())
        .with_session("s-1".to_string());

    assert_eq!(full.reason.as_deref(), Some("started"));
    assert_eq!(full.session_id.as_deref(), Some("s-1"));
    assert_eq!((full.key.as_str(), full.ts), ("LOC-1", bare.ts));
}
