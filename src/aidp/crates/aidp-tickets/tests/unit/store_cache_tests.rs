//! The note and config caches of `TicketStore`: unchanged notes are not read again, written ones are.

use super::*;
use crate::model::Source;
use aidp_testkit::TempWorkspace;
use std::sync::atomic::Ordering;

#[path = "test_support.rs"]
#[allow(clippy::duplicate_mod)]
mod test_support;

const KEY: &str = "LOC-1";
const OTHER_KEY: &str = "LOC-2";
const NEW_SUMMARY: &str = "changed summary that is longer";
const NEW_PREFIX: &str = "ZZZZZZZZ";
const NEW_CONFIG: &str = "local:\n  key_prefix: ZZZZZZZZ\n";
const BODY: &str = "body\n";

fn reads() -> usize {
    NOTE_READS.load(Ordering::Relaxed)
}

fn note_path(vault: &Path, key: &str) -> PathBuf {
    vault
        .join(TODO_DIR)
        .join(test_support::SERVICE)
        .join(format!("{key}.md"))
}

fn write_note(vault: &Path, key: &str, summary: &str) {
    let mut ticket = test_support::ticket(key, Source::Local);
    ticket.summary = summary.to_string();
    let path = note_path(vault, key);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let text = note::render(&ticket, BODY, &serde_yaml::Mapping::new());
    fs::write(path, text).unwrap();
}

#[test]
fn a_second_listing_does_not_read_unchanged_notes_again() {
    let workspace = TempWorkspace::new("store-cache-hit");
    let store = TicketStore::open(workspace.path()).unwrap();
    write_note(workspace.path(), KEY, KEY);
    assert_eq!(store.list(&ListFilter::default()).len(), 1);
    let after_first = reads();
    assert_eq!(store.list(&ListFilter::default()).len(), 1);
    assert_eq!(reads(), after_first);
}

#[test]
fn a_modified_note_is_read_again() {
    let workspace = TempWorkspace::new("store-cache-modified");
    let store = TicketStore::open(workspace.path()).unwrap();
    write_note(workspace.path(), KEY, KEY);
    store.list(&ListFilter::default());
    write_note(workspace.path(), KEY, NEW_SUMMARY);
    let tickets = store.list(&ListFilter::default());
    assert_eq!(tickets[0].summary, NEW_SUMMARY);
}

#[test]
fn a_deleted_note_leaves_the_listing_and_the_cache() {
    let workspace = TempWorkspace::new("store-cache-deleted");
    let store = TicketStore::open(workspace.path()).unwrap();
    write_note(workspace.path(), KEY, KEY);
    write_note(workspace.path(), OTHER_KEY, OTHER_KEY);
    assert_eq!(store.list(&ListFilter::default()).len(), 2);
    let path = note_path(workspace.path(), OTHER_KEY);
    fs::remove_file(&path).unwrap();
    assert_eq!(store.list(&ListFilter::default()).len(), 1);
    assert!(!lock(&NOTE_CACHE).contains_key(&path));
}

#[test]
fn a_saved_ticket_is_listed_with_its_new_content() {
    let workspace = TempWorkspace::new("store-cache-save");
    let store = TicketStore::open(workspace.path()).unwrap();
    let mut ticket = test_support::ticket(KEY, Source::Local);
    let extra = serde_yaml::Mapping::new();
    store.save(&mut ticket, BODY, &extra).unwrap();
    store.list(&ListFilter::default());
    ticket.summary = NEW_SUMMARY.to_string();
    store.save(&mut ticket, BODY, &extra).unwrap();
    assert_eq!(store.list(&ListFilter::default())[0].summary, NEW_SUMMARY);
}

#[test]
fn open_reuses_the_config_until_the_file_changes() {
    let workspace = TempWorkspace::new("store-cache-config");
    let first = TicketStore::open(workspace.path()).unwrap();
    assert_ne!(first.config().local.key_prefix, NEW_PREFIX);
    let path = workspace.path().join(TODO_DIR).join(CONFIG_FILE);
    fs::write(&path, NEW_CONFIG).unwrap();
    let second = TicketStore::open(workspace.path()).unwrap();
    assert_eq!(second.config().local.key_prefix, NEW_PREFIX);
}
