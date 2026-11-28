use super::*;
use crate::flows::import::import_vault;
use aidp_flows::FlowDef;
use aidp_testkit::TempWorkspace;

const REPO: &str = "game";
const KEY: &str = "GH-1";
const OTHER_KEY: &str = "GH-2";
const NOW: &str = "2026-01-01T00:00:00Z";
const LATER: &str = "2026-01-02T00:00:00Z";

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

fn changes_made(store: &FlowStore) -> i64 {
    store
        .database()
        .unwrap()
        .read(|connection| Ok(connection.total_changes() as i64))
        .unwrap()
}

#[test]
fn saving_an_unchanged_state_or_runtime_writes_no_row() {
    let root = TempWorkspace::new("flow-store-unchanged");
    let store = store(&root);
    let mut runtime = Runtime::default();
    runtime
        .sessions
        .insert("step".to_string(), "session-1".to_string());
    store
        .save_state(REPO, &state(KEY, FlowStatus::Running), NOW)
        .unwrap();
    store.save_runtime(REPO, KEY, &runtime).unwrap();
    let written = changes_made(&store);

    store
        .save_state(REPO, &state(KEY, FlowStatus::Running), LATER)
        .unwrap();
    store.save_runtime(REPO, KEY, &runtime).unwrap();

    assert_eq!(changes_made(&store), written);
    assert_eq!(store.index_get(KEY).unwrap().updated_at, NOW);
    store
        .save_state(REPO, &state(KEY, FlowStatus::Done), LATER)
        .unwrap();
    assert_eq!(changes_made(&store), written + 1);
    assert_eq!(store.index_get(KEY).unwrap().updated_at, LATER);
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

fn legacy_flows(root: &TempWorkspace, keys: &[&str]) {
    for key in keys {
        let flow_dir = root
            .child("vault/Pipelines")
            .join(REPO)
            .join(key)
            .join("flow");
        std::fs::create_dir_all(&flow_dir).unwrap();
        std::fs::write(
            flow_dir.join("state.json"),
            serde_json::to_string(&state(key, FlowStatus::Running)).unwrap(),
        )
        .unwrap();
        std::fs::write(
            flow_dir.join("journal.jsonl"),
            "{\"at\":\"t\",\"line\":\"one\"}\n",
        )
        .unwrap();
    }
}

fn run_sql(database: &aidp_state::StateDb, sql: &'static str) {
    database
        .write(|transaction| Ok(transaction.execute_batch(sql)?))
        .unwrap();
}

#[test]
fn a_resumed_flow_import_reports_every_flow_it_brought_in() {
    let root = TempWorkspace::new("flow-import-resume");
    legacy_flows(&root, &["GH-1", "GH-2", "GH-3", "GH-4", "GH-5"]);
    let database = aidp_state::StateDb::open_in_memory().unwrap();
    let vault = root.child("vault");
    let state_dir = root.child("state");
    let interrupted =
        crate::flows::import::import_vault_in_batches(&database, &vault, &state_dir, 2, Some(2))
            .unwrap();
    assert!(interrupted.is_none());
    let report =
        crate::flows::import::import_vault_in_batches(&database, &vault, &state_dir, 2, None)
            .unwrap()
            .unwrap();
    assert_eq!((report.flows, report.journal_lines), (5, 5));
}

#[test]
fn a_flow_row_that_cannot_be_written_is_counted_and_skipped_and_the_batch_commits() {
    let root = TempWorkspace::new("flow-import-bad-row");
    legacy_flows(&root, &["GH-1", "GH-2", "GH-3"]);
    let database = aidp_state::StateDb::open_in_memory().unwrap();
    run_sql(
        &database,
        "CREATE TRIGGER refuse BEFORE INSERT ON flows WHEN new.key = 'GH-2' BEGIN SELECT RAISE(ABORT, 'refused row'); END",
    );
    let report = import_vault(&database, &root.child("vault"), &root.child("state"))
        .unwrap()
        .unwrap();
    assert_eq!((report.flows, report.unreadable), (2, 1));
    assert!(
        import_vault(&database, &root.child("vault"), &root.child("state"))
            .unwrap()
            .is_none()
    );
}

#[test]
fn a_flow_import_failing_three_times_the_same_way_is_given_up_until_a_retry() {
    let root = TempWorkspace::new("flow-import-give-up");
    legacy_flows(&root, &["GH-1"]);
    let database = aidp_state::StateDb::open_in_memory().unwrap();
    run_sql(
        &database,
        "CREATE TRIGGER no_marker BEFORE INSERT ON meta WHEN new.key LIKE 'flows_imported:%' BEGIN SELECT RAISE(ABORT, 'no marker'); END",
    );
    for _ in 0..aidp_state::models::constants::import_state::FAILURE_LIMIT {
        assert!(import_vault(&database, &root.child("vault"), &root.child("state")).is_err());
    }
    assert!(
        import_vault(&database, &root.child("vault"), &root.child("state"))
            .unwrap()
            .is_none()
    );
    run_sql(&database, "DROP TRIGGER no_marker");
    assert_eq!(
        aidp_state::import_state::clear_failures(&database).unwrap(),
        1
    );
    assert!(
        import_vault(&database, &root.child("vault"), &root.child("state"))
            .unwrap()
            .is_some()
    );
}
