use super::*;
use crate::flows::import::import_vault;
use aidp_flows::FlowDef;
use aidp_testkit::TempWorkspace;

const REPO: &str = "game";
const KEY: &str = "GH-1";
const OTHER_KEY: &str = "GH-2";
const NOW: &str = "2026-01-01T00:00:00Z";

fn store(root: &TempWorkspace) -> FlowStore {
    FlowStore::new(root.child("vault"), root.child("state"))
}

fn state(key: &str, status: FlowStatus) -> FlowState {
    let mut state = FlowState::new(key, FlowDef::default());
    state.status = status;
    state
}

#[test]
fn state_runtime_and_journal_round_trip_through_the_database() {
    let root = TempWorkspace::new("flow-store-roundtrip");
    let store = store(&root);
    store
        .save_state(REPO, &state(KEY, FlowStatus::Running), NOW)
        .unwrap();
    let mut runtime = Runtime::default();
    runtime
        .sessions
        .insert("step".to_string(), "session-1".to_string());
    store.save_runtime(REPO, KEY, &runtime).unwrap();
    store.append_journal(
        REPO,
        KEY,
        &JournalLine {
            at: NOW.to_string(),
            line: "started".to_string(),
            actor: None,
            id: None,
        },
    );
    assert_eq!(store.load_state(REPO, KEY).unwrap().key, KEY);
    assert_eq!(store.load_runtime(REPO, KEY), runtime);
    assert_eq!(store.read_journal(REPO, KEY).len(), 1);
    assert_eq!(store.index_get(KEY).unwrap().repo, REPO);
    assert!(!root.child("vault").exists());
    assert!(!root.child("state").join("flows").exists());
}

#[test]
fn the_active_index_skips_ended_flows() {
    let root = TempWorkspace::new("flow-store-active");
    let store = store(&root);
    store
        .save_state(REPO, &state(KEY, FlowStatus::Running), NOW)
        .unwrap();
    store
        .save_state(REPO, &state(OTHER_KEY, FlowStatus::Done), NOW)
        .unwrap();
    assert_eq!(store.index().len(), 2);
    let active = store.index_active();
    assert_eq!(active.keys().collect::<Vec<_>>(), vec![KEY]);
}

#[test]
fn reports_are_numbered_by_the_counter_without_listing_the_folder() {
    let root = TempWorkspace::new("flow-store-reports");
    let store = store(&root);
    store
        .save_state(REPO, &state(KEY, FlowStatus::Running), NOW)
        .unwrap();
    let first = store.write_report(REPO, KEY, "a").unwrap();
    let second = store.write_report(REPO, KEY, "b").unwrap();
    assert!(first.ends_with("1.md"));
    assert!(second.ends_with("2.md"));
}

#[test]
fn the_legacy_files_are_imported_once_and_left_untouched() {
    let root = TempWorkspace::new("flow-store-import");
    let flow_dir = root
        .child("vault/Pipelines")
        .join(REPO)
        .join(KEY)
        .join("flow");
    std::fs::create_dir_all(flow_dir.join("reports")).unwrap();
    let legacy = state(KEY, FlowStatus::Running);
    let state_file = flow_dir.join("state.json");
    std::fs::write(&state_file, serde_json::to_string(&legacy).unwrap()).unwrap();
    std::fs::write(
        flow_dir.join("journal.jsonl"),
        "{\"at\":\"t\",\"line\":\"one\"}\nnot json\n{\"at\":\"t\",\"line\":\"two\"}\n",
    )
    .unwrap();
    std::fs::write(flow_dir.join("reports/3.md"), "r").unwrap();
    let before = std::fs::read(&state_file).unwrap();
    let store = store(&root);
    assert_eq!(store.load_state(REPO, KEY).unwrap().key, KEY);
    assert_eq!(store.read_journal(REPO, KEY).len(), 2);
    assert!(store
        .write_report(REPO, KEY, "x")
        .unwrap()
        .ends_with("4.md"));
    assert_eq!(std::fs::read(&state_file).unwrap(), before);
    let database = store.database().unwrap();
    let again = import_vault(&database, &root.child("vault"), &root.child("state")).unwrap();
    assert!(again.is_none());
}
