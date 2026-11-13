//! `TicketStore::list_live` leaves the finished tickets out before they are parsed or counted.

use super::*;
use crate::model::Source;
use aidp_testkit::TempWorkspace;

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
const INCOMPLETE_NOTE: &str = "LOC-6.md";
const INCOMPLETE_TEXT: &str = "---\naidp: ticket\nstatus: done\n---\nbody\n";

fn write_note(vault: &Path, key: &str, status: Status, labels: &[&str]) {
    let mut ticket = test_support::ticket(key, Source::Local);
    ticket.status = status;
    ticket.labels = labels.iter().map(|label| label.to_string()).collect();
    ticket.recompute_derived();
    let dir = vault.join("TODO").join(SERVICE_DIR);
    fs::create_dir_all(&dir).unwrap();
    let text = note::render(&ticket, "body\n", &serde_yaml::Mapping::new());
    fs::write(dir.join(format!("{key}.md")), text).unwrap();
}

fn keys(tickets: &[Ticket]) -> Vec<&str> {
    let mut keys: Vec<&str> = tickets.iter().map(|ticket| ticket.key.as_str()).collect();
    keys.sort_unstable();
    keys
}

fn seeded(tag: &str) -> (TempWorkspace, TicketStore) {
    let workspace = TempWorkspace::new(tag);
    let store = TicketStore::open(workspace.path()).unwrap();
    let vault = workspace.path();
    write_note(vault, LIVE_KEY, Status::Todo, &[]);
    write_note(vault, DONE_KEY, Status::Done, &[]);
    write_note(vault, CANCELLED_KEY, Status::Cancelled, &[]);
    write_note(vault, LABELLED_KEY, Status::InProgress, &[DONE_LABEL]);
    write_note(vault, BLOCKED_KEY, Status::Blocked, &[]);
    (workspace, store)
}

#[test]
fn the_live_listing_leaves_out_done_cancelled_and_done_labelled_tickets() {
    let (_workspace, store) = seeded("live_listing_default");

    let live = store.list_live(&ListFilter::default());

    assert_eq!(keys(&live), vec![LIVE_KEY, BLOCKED_KEY]);
}

#[test]
fn the_plain_listing_still_returns_every_ticket() {
    let (_workspace, store) = seeded("live_listing_plain");

    let every = store.list(&ListFilter::default());

    assert_eq!(every.len(), 5);
}

#[test]
fn the_live_listing_still_honours_the_other_filters() {
    let (_workspace, store) = seeded("live_listing_filters");

    let blocked = store.list_live(&ListFilter {
        status: vec![Status::Blocked],
        ..ListFilter::default()
    });

    assert_eq!(keys(&blocked), vec![BLOCKED_KEY]);
}

#[test]
fn a_finished_note_is_skipped_on_its_frontmatter_without_a_full_parse() {
    let (workspace, _store) = seeded("live_listing_no_parse");
    let dir = workspace.path().join("TODO").join(SERVICE_DIR);
    fs::write(dir.join(INCOMPLETE_NOTE), INCOMPLETE_TEXT).unwrap();

    let mut live = Vec::new();
    collect_notes(&dir, &[], Some(DONE_LABEL), &mut live);

    let keys: Vec<&str> = live.iter().map(|(ticket, _)| ticket.key.as_str()).collect();
    assert!(!keys.contains(&DONE_KEY));
    assert!(!keys.contains(&CANCELLED_KEY));
    assert!(live
        .iter()
        .all(|(_, path)| path.file_name().unwrap() != INCOMPLETE_NOTE));
}

#[test]
fn a_done_ticket_is_still_readable_by_key() {
    let (_workspace, store) = seeded("live_listing_get");

    let (ticket, _, _) = store.get(DONE_KEY).unwrap();

    assert_eq!(ticket.status, Status::Done);
}
