use super::*;
use crate::flows::import::import_vault;
use aidp_flows::{FlowDef, Step, StepKind};
use aidp_testkit::temp_workspace::TempWorkspace;
use serde_json::json;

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
    assert_eq!(store.read_journal(REPO, KEY).unwrap().len(), 1);
    assert_eq!(store.index_get(KEY).unwrap().repo, REPO);
    assert!(!root.child("vault").exists());
    assert!(!root.child("state").join("flows").exists());
}

fn changes_made(store: &FlowStore) -> i64 {
    store
        .database()
        .unwrap()
        .read_writer(|connection| Ok(connection.total_changes() as i64))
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
fn the_flows_of_one_ticket_are_found_by_key_or_by_ticket_snapshot() {
    let root = TempWorkspace::new("flow-store-naming");
    let store = store(&root);
    let mut other_run = state("run-7", FlowStatus::Running);
    other_run.ticket = json!({ "key": KEY });
    let mut ended = state("run-8", FlowStatus::Done);
    ended.ticket = json!({ "key": KEY });
    for (flow, at) in [
        (state(KEY, FlowStatus::Running), NOW),
        (other_run, LATER),
        (ended, LATER),
        (state(OTHER_KEY, FlowStatus::Running), NOW),
    ] {
        store.save_state(REPO, &flow, at).unwrap();
    }
    let keys: Vec<String> = store
        .index_active_naming(KEY)
        .into_iter()
        .map(|entry| entry.key)
        .collect();
    assert_eq!(keys, ["run-7", KEY]);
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
    assert_eq!(store.read_journal(REPO, KEY).unwrap().len(), 2);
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

fn run_sql(database: &aidp_state::db::StateDb, sql: &'static str) {
    database
        .write(|transaction| Ok(transaction.execute_batch(sql)?))
        .unwrap();
}

#[test]
fn a_resumed_flow_import_reports_every_flow_it_brought_in() {
    let root = TempWorkspace::new("flow-import-resume");
    legacy_flows(&root, &["GH-1", "GH-2", "GH-3", "GH-4", "GH-5"]);
    let database = aidp_state::db::StateDb::open_in_memory().unwrap();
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
    let database = aidp_state::db::StateDb::open_in_memory().unwrap();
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
    let database = aidp_state::db::StateDb::open_in_memory().unwrap();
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

const DEF_SQL: &str = "SELECT f.state, c.def, c.ticket FROM flows f JOIN flow_cold c ON c.flow = f.num WHERE f.key = ?1";
const OLD_SCHEMA_VERSION: usize = 14;
const OLD_FLOW_INSERT: &str = "INSERT INTO flows (key, repo, service, flow, status, is_active, updated_at, state, runtime) VALUES (?1, ?2, 'svc', 'delivery', 'running', 1, ?3, ?4, '{}')";
const OLD_JOURNAL_INSERT: &str =
    "INSERT INTO flow_journal (key, at, line) VALUES (?1, ?2, 'started')";

fn defined_state(key: &str, id: &str, steps: usize) -> FlowState {
    let def = FlowDef {
        id: id.to_string(),
        version: 3,
        steps: (0..steps)
            .map(|index| Step::new(format!("step-{index}"), StepKind::Action))
            .collect(),
        ..FlowDef::default()
    };
    let mut state = FlowState::new(key, def);
    state.ticket = json!({ "key": key, "service": "svc", "summary": "A ticket" });
    state
}

fn stored_cold(store: &FlowStore, key: &str) -> (String, String, String) {
    store
        .database()
        .unwrap()
        .read(|connection| {
            Ok(connection.query_row(DEF_SQL, [key], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?))
            })?)
        })
        .unwrap()
}

#[test]
fn the_definition_and_ticket_are_stored_cold_and_come_back_with_the_state() {
    let root = TempWorkspace::new("flow-store-cold");
    let store = store(&root);
    let saved = defined_state(KEY, "delivery", 4);
    store.save_state(REPO, &saved, NOW).unwrap();

    let (hot, def, ticket) = stored_cold(&store, KEY);

    assert!(!hot.contains("\"def\"") && !hot.contains("A ticket"));
    assert!(def.contains("step-3"));
    assert!(ticket.contains("A ticket"));
    assert_eq!(store.load_state(REPO, KEY).unwrap(), saved);
}

#[test]
fn a_later_save_leaves_the_cold_row_alone_and_a_new_run_replaces_it() {
    let root = TempWorkspace::new("flow-store-cold-once");
    let store = store(&root);
    let mut saved = defined_state(KEY, "delivery", 4);
    store.save_state(REPO, &saved, NOW).unwrap();
    let written = changes_made(&store);

    saved.seq = 7;
    store.save_state(REPO, &saved, LATER).unwrap();
    assert_eq!(changes_made(&store), written + 1);

    let rerun = defined_state(KEY, "hotfix", 2);
    store.save_state(REPO, &rerun, LATER).unwrap();
    assert_eq!(store.load_state(REPO, KEY).unwrap(), rerun);
    assert!(stored_cold(&store, KEY).1.contains("hotfix"));
}

#[test]
fn an_empty_definition_is_stored_as_none_and_loads_back_equal() {
    let root = TempWorkspace::new("flow-store-bare-def");
    let store = store(&root);
    let named = FlowDef {
        id: "delivery".to_string(),
        ..FlowDef::default()
    };
    for bare in [FlowDef::default(), named] {
        let saved = FlowState::new(KEY, bare);
        store.save_state(REPO, &saved, NOW).unwrap();
        assert_eq!(store.load_state(REPO, KEY).unwrap(), saved);
        assert_eq!(stored_cold_def(&store, KEY), None);
    }
}

fn stored_cold_def(store: &FlowStore, key: &str) -> Option<String> {
    store
        .database()
        .unwrap()
        .read(|connection| {
            Ok(connection.query_row(
                "SELECT c.def FROM flows f JOIN flow_cold c ON c.flow = f.num WHERE f.key = ?1",
                [key],
                |row| row.get(0),
            )?)
        })
        .unwrap()
}

#[test]
fn listing_flows_never_reads_the_cold_table() {
    let root = TempWorkspace::new("flow-store-list");
    let store = store(&root);
    store
        .save_state(REPO, &defined_state(KEY, "delivery", 2), NOW)
        .unwrap();
    aidp_state::statement_trace::start();
    assert_eq!(store.index().len(), 1);
    assert_eq!(store.index_active().len(), 1);
    assert!(store.index_get(KEY).is_some());
    let statements = aidp_state::statement_trace::finish();
    assert_eq!(statements.len(), 3);
    assert!(statements.iter().all(|sql| !sql.contains("flow_cold")));
}

#[test]
fn a_database_from_before_the_cold_table_migrates_and_loads_its_flows() {
    let root = TempWorkspace::new("flow-store-old-shape");
    let saved = defined_state(KEY, "delivery", 3);
    let old_text = serde_json::to_string(&saved).unwrap();
    let path = aidp_state::paths::db_path(&root.child("state"));
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    {
        let connection = rusqlite::Connection::open(&path).unwrap();
        for script in &aidp_state::models::constants::schema::MIGRATIONS[..OLD_SCHEMA_VERSION] {
            connection.execute_batch(script).unwrap();
        }
        connection
            .pragma_update(None, "user_version", OLD_SCHEMA_VERSION)
            .unwrap();
        connection
            .execute(OLD_FLOW_INSERT, params![KEY, REPO, NOW, old_text])
            .unwrap();
        connection
            .execute(OLD_JOURNAL_INSERT, params![KEY, NOW])
            .unwrap();
    }
    let store = store(&root);

    assert_eq!(store.load_state(REPO, KEY).unwrap(), saved);
    assert_eq!(store.read_journal(REPO, KEY).unwrap().len(), 1);
    assert_eq!(store.index_get(KEY).unwrap().flow, "delivery");
    let exported = store.export(REPO, KEY).unwrap();
    assert!(exported.state.contains("step-2") && exported.state.contains("A ticket"));
    store
        .database()
        .unwrap()
        .write(|transaction| {
            transaction.execute_batch("VACUUM")?;
            Ok(())
        })
        .ok();
    assert_eq!(store.load_state(REPO, KEY).unwrap(), saved);
}

const OLD_SESSION_INSERT: &str = "INSERT INTO sessions (id, project_id, project_name, status, started_at, origin_kind, workspace_key, data) VALUES (?1, 'p', 'p', 'running', ?2, 'manual', 'w', ?3)";
const CORRUPT_TEXT: &str = "{not json";
const BEFORE_SESSION_COLD: usize = 11;

#[test]
fn a_corrupt_row_does_not_block_the_cold_migrations_and_only_fails_its_own_load() {
    let root = TempWorkspace::new("flow-store-corrupt-row");
    let saved = defined_state(KEY, "delivery", 3);
    let path = aidp_state::paths::db_path(&root.child("state"));
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    {
        let connection = rusqlite::Connection::open(&path).unwrap();
        for script in &aidp_state::models::constants::schema::MIGRATIONS[..BEFORE_SESSION_COLD] {
            connection.execute_batch(script).unwrap();
        }
        connection
            .pragma_update(None, "user_version", BEFORE_SESSION_COLD)
            .unwrap();
        connection
            .execute(OLD_SESSION_INSERT, params!["s1", NOW, CORRUPT_TEXT])
            .unwrap();
        let good = serde_json::to_string(&saved).unwrap();
        connection
            .execute(OLD_FLOW_INSERT, params![KEY, REPO, NOW, good])
            .unwrap();
        connection
            .execute(OLD_FLOW_INSERT, params![OTHER_KEY, REPO, NOW, CORRUPT_TEXT])
            .unwrap();
    }
    let store = store(&root);

    assert_eq!(store.load_state(REPO, KEY).unwrap(), saved);
    assert!(store.load_state(REPO, OTHER_KEY).is_none());
}

const CUTOFF: &str = "2026-02-01T00:00:00Z";
const LONG_AGO: &str = "2026-01-01T00:00:00Z";
const RECENT: &str = "2026-03-01T00:00:00Z";
const PLAN_SQL_PREFIX: &str = "EXPLAIN QUERY PLAN ";

fn journal_line(text: &str) -> JournalLine {
    JournalLine {
        at: NOW.to_string(),
        line: text.to_string(),
        actor: None,
        id: None,
    }
}

fn plan_of(store: &FlowStore, sql: &str) -> String {
    store
        .database()
        .unwrap()
        .read(|connection| {
            let mut statement = connection.prepare(&format!("{PLAN_SQL_PREFIX}{sql}"))?;
            let details = statement
                .query_map(params![CUTOFF, 10], |row| row.get::<_, String>(3))?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(details.join(" | "))
        })
        .unwrap()
}

#[test]
fn only_old_final_flows_lose_their_definition_journal_and_reports() {
    let root = TempWorkspace::new("flow-store-purge");
    let store = store(&root);
    let cases = [
        ("OLD-DONE", FlowStatus::Done, LONG_AGO),
        ("OLD-ABORTED", FlowStatus::Aborted, LONG_AGO),
        ("OLD-FAILED", FlowStatus::Failed, LONG_AGO),
        ("NEW-DONE", FlowStatus::Done, RECENT),
    ];
    for (key, status, at) in cases {
        let mut saved = defined_state(key, "delivery", 3);
        saved.status = status;
        store.save_state(REPO, &saved, at).unwrap();
        store.append_journal(REPO, key, &journal_line("started"));
        store.write_report(REPO, key, "report").unwrap();
    }

    let purged = store.purge_details(CUTOFF, 10).unwrap();

    assert_eq!(purged, vec!["OLD-DONE", "OLD-ABORTED"]);
    for key in ["OLD-DONE", "OLD-ABORTED"] {
        let loaded = store.load_state(REPO, key).unwrap();
        assert_eq!(loaded.def.id, "delivery");
        assert!(loaded.def.steps.is_empty());
        assert_eq!(loaded.ticket["summary"], "A ticket");
        assert!(store.read_journal(REPO, key).unwrap().is_empty());
        assert!(!store.flow_dir(REPO, key).join(REPORTS_DIR).exists());
        assert!(store.detail_purged(key).unwrap());
        assert_eq!(store.index_get(key).unwrap().status, store_status(key));
    }
    for key in ["OLD-FAILED", "NEW-DONE"] {
        assert_eq!(store.load_state(REPO, key).unwrap().def.steps.len(), 3);
        assert_eq!(store.read_journal(REPO, key).unwrap().len(), 1);
        assert!(store.flow_dir(REPO, key).join(REPORTS_DIR).exists());
        assert!(!store.detail_purged(key).unwrap());
    }
    assert!(store.purge_details(CUTOFF, 10).unwrap().is_empty());
}

#[test]
fn a_flow_without_a_known_time_or_without_a_state_is_never_purged() {
    let root = TempWorkspace::new("flow-store-purge-untimed");
    let flow_dir = root
        .child("vault/Pipelines")
        .join(REPO)
        .join(KEY)
        .join("flow");
    std::fs::create_dir_all(&flow_dir).unwrap();
    std::fs::write(
        flow_dir.join("state.json"),
        serde_json::to_string(&state(KEY, FlowStatus::Done)).unwrap(),
    )
    .unwrap();
    let store = store(&root);
    store
        .save_runtime(REPO, OTHER_KEY, &Runtime::default())
        .unwrap();
    store.index_get(KEY).unwrap();

    assert!(store.purge_details(CUTOFF, 10).unwrap().is_empty());
    assert!(!store.detail_purged(KEY).unwrap());
    assert!(!store.detail_purged(OTHER_KEY).unwrap());
    assert!(!store.index_get(KEY).unwrap().updated_at.is_empty());
}

fn store_status(key: &str) -> FlowStatus {
    if key == "OLD-DONE" {
        FlowStatus::Done
    } else {
        FlowStatus::Aborted
    }
}

#[test]
fn a_purge_takes_at_most_its_limit_oldest_first() {
    let root = TempWorkspace::new("flow-store-purge-limit");
    let store = store(&root);
    for (key, at) in [
        ("B", "2026-01-02T00:00:00Z"),
        ("A", LONG_AGO),
        ("C", "2026-01-03T00:00:00Z"),
    ] {
        store
            .save_state(REPO, &state(key, FlowStatus::Done), at)
            .unwrap();
    }
    assert_eq!(store.purge_details(CUTOFF, 2).unwrap(), vec!["A", "B"]);
    assert_eq!(store.purge_details(CUTOFF, 2).unwrap(), vec!["C"]);
}

#[test]
fn a_purged_flow_resaved_by_the_daemon_stays_purged_and_a_new_run_brings_its_definition_back() {
    let root = TempWorkspace::new("flow-store-purge-resave");
    let store = store(&root);
    let mut finished = defined_state(KEY, "delivery", 3);
    finished.status = FlowStatus::Done;
    store.save_state(REPO, &finished, LONG_AGO).unwrap();
    store.purge_details(CUTOFF, 10).unwrap();

    let mut marked = store.load_state(REPO, KEY).unwrap();
    marked.effects_applied.insert("released".to_string());
    store.save_state(REPO, &marked, RECENT).unwrap();
    assert!(store.detail_purged(KEY).unwrap());
    assert_eq!(stored_cold_def(&store, KEY), None);
    assert_eq!(
        store.load_state(REPO, KEY).unwrap().ticket["summary"],
        "A ticket"
    );

    let rerun = defined_state(KEY, "delivery", 5);
    store.save_state(REPO, &rerun, RECENT).unwrap();
    assert!(!store.detail_purged(KEY).unwrap());
    assert_eq!(store.load_state(REPO, KEY).unwrap(), rerun);
}

#[test]
fn the_active_and_purge_reads_use_their_partial_indexes() {
    let root = TempWorkspace::new("flow-store-plans");
    let store = store(&root);
    store
        .save_state(REPO, &state(KEY, FlowStatus::Running), NOW)
        .unwrap();
    assert!(plan_of(&store, SELECT_PURGEABLE_FLOWS).contains("flows_purgeable"));
    let active = store
        .database()
        .unwrap()
        .read(|connection| {
            let mut statement =
                connection.prepare(&format!("{PLAN_SQL_PREFIX}{SELECT_ACTIVE_FLOWS}"))?;
            let details = statement
                .query_map([], |row| row.get::<_, String>(3))?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(details.join(" | "))
        })
        .unwrap();
    assert!(active.contains("flows_active"), "{active}");
}

#[test]
fn an_unreadable_database_is_an_error_not_an_empty_answer() {
    let dir = tempfile::tempdir().unwrap();
    let state_dir = dir.path().join("state");
    std::fs::write(&state_dir, "not a directory").unwrap();
    let store = FlowStore::new(dir.path().to_path_buf(), state_dir);
    assert!(store.read_index_entry(KEY).is_err());
    assert!(store.read_journal(REPO, KEY).is_err());
    assert!(store.detail_purged(KEY).is_err());
    let unreadable = anyhow::Error::from(store.read_state(KEY).unwrap_err());
    let answer = aidp_gateway_base::models::api_error::ApiError::from(&unreadable);
    assert_eq!(answer.status.status(), 500);
}
