//! `TicketStore::list_live` leaves the finished tickets out in the SQL query itself.

use super::*;
use crate::model::Source;
use aidp_testkit::temp_workspace::TempWorkspace;

#[path = "test_support.rs"]
#[allow(clippy::duplicate_mod)]
mod test_support;

const SERVICE_DIR: &str = "svc";
const DONE_LABEL: &str = "aidp:done";
const LIVE_KEY: &str = "LOC-1";
const DONE_KEY: &str = "LOC-2";
const CANCELLED_KEY: &str = "LOC-3";
const LABELLED_KEY: &str = "LOC-4";
const BLOCKED_KEY: &str = "LOC-5";

fn write_note(store: &TicketStore, key: &str, status: Status, labels: &[&str]) {
    let mut ticket = test_support::ticket(key, Source::Local);
    ticket.service = SERVICE_DIR.to_string();
    ticket.status = status;
    ticket.labels = labels.iter().map(|label| label.to_string()).collect();
    test_support::seed(store, &ticket);
}

fn keys(tickets: &[Ticket]) -> Vec<&str> {
    let mut keys: Vec<&str> = tickets.iter().map(|ticket| ticket.key.as_str()).collect();
    keys.sort_unstable();
    keys
}

fn seeded(tag: &str) -> (TempWorkspace, TicketStore) {
    let workspace = TempWorkspace::new(tag);
    let store = TicketStore::open(workspace.path()).unwrap();
    write_note(&store, LIVE_KEY, Status::Todo, &[]);
    write_note(&store, DONE_KEY, Status::Done, &[]);
    write_note(&store, CANCELLED_KEY, Status::Cancelled, &[]);
    write_note(&store, LABELLED_KEY, Status::InProgress, &[DONE_LABEL]);
    write_note(&store, BLOCKED_KEY, Status::Blocked, &[]);
    (workspace, store)
}

#[test]
fn the_live_listing_leaves_out_done_cancelled_and_done_labelled_tickets() {
    let (_workspace, store) = seeded("live_listing_default");

    let live = store.list_live(&ListFilter::default()).unwrap();

    assert_eq!(keys(&live), vec![LIVE_KEY, BLOCKED_KEY]);
}

#[test]
fn the_plain_listing_still_returns_every_ticket() {
    let (_workspace, store) = seeded("live_listing_plain");

    let every = store.list(&ListFilter::default()).unwrap();

    assert_eq!(every.len(), 5);
}

#[test]
fn the_live_listing_still_honours_the_other_filters() {
    let (_workspace, store) = seeded("live_listing_filters");

    let blocked = store
        .list_live(&ListFilter {
            status: vec![Status::Blocked],
            ..ListFilter::default()
        })
        .unwrap();

    assert_eq!(keys(&blocked), vec![BLOCKED_KEY]);
}

#[test]
fn listing_never_looks_for_a_ticket_folder() {
    let (workspace, store) = seeded("live_listing_no_todo");

    assert_eq!(store.list_live(&ListFilter::default()).unwrap().len(), 2);
    assert!(!workspace.path().join("TODO").exists());
}

#[test]
fn a_done_ticket_is_still_readable_by_key() {
    let (_workspace, store) = seeded("live_listing_get");

    let (ticket, _, _) = store.get(DONE_KEY).unwrap();

    assert_eq!(ticket.status, Status::Done);
}
