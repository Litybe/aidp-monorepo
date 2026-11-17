use super::*;
use crate::run::{import_report, import_tree};
use crate::run::{StageState, StageStatus};
use std::path::PathBuf;

const RUN_ID: &str = "20260101-000000-aaaa";
const OTHER_RUN_ID: &str = "20260102-000000-bbbb";
const FEATURE: &str = "LOC-7";
const REPO: &str = "cheat";

fn state(run_id: &str, run_dir: &Path, status: StageStatus) -> RunState {
    RunState {
        run_id: run_id.into(),
        pipeline_id: "dev".into(),
        pipeline_path: run_dir.join("effective-pipeline.yaml"),
        workspace_root: run_dir.to_path_buf(),
        run_dir: run_dir.to_path_buf(),
        started_at: "2026-01-01T00:00:00+00:00".into(),
        repo: Some(REPO.into()),
        feature: Some(FEATURE.into()),
        stages: vec![StageState {
            name: "plan".into(),
            status,
            stage_dir: run_dir.join("plan"),
            ..Default::default()
        }],
        ..Default::default()
    }
}

#[test]
fn a_saved_run_loads_back_and_leaves_no_file_behind() {
    let database = StateDb::open_in_memory().unwrap();
    let missing_dir = PathBuf::from("/nonexistent/run-dir");
    save_in(
        &database,
        &state(RUN_ID, &missing_dir, StageStatus::Success),
        None,
    )
    .unwrap();

    let loaded = load_from(&database, RUN_ID).unwrap();
    assert_eq!(loaded.run_id, RUN_ID);
    assert!(!missing_dir.exists());
    let stages: i64 = database
        .read(|connection| {
            Ok(connection.query_row(
                "SELECT COUNT(*) FROM run_stages WHERE run_id = ?1",
                [RUN_ID],
                |row| row.get(0),
            )?)
        })
        .unwrap();
    assert_eq!(stages, 1);
}

#[test]
fn open_runs_are_listed_from_the_index_without_touching_the_filesystem() {
    let database = StateDb::open_in_memory().unwrap();
    let missing_dir = PathBuf::from("/nonexistent/run-dir");
    save_in(
        &database,
        &state(RUN_ID, &missing_dir, StageStatus::InProgress),
        None,
    )
    .unwrap();
    save_in(
        &database,
        &state(OTHER_RUN_ID, &missing_dir, StageStatus::Success),
        None,
    )
    .unwrap();

    let open = list(
        &database,
        &RunFilter {
            only_open: true,
            ..RunFilter::default()
        },
    )
    .unwrap();
    let ids: Vec<&str> = open
        .iter()
        .map(|record| record.state.run_id.as_str())
        .collect();
    assert_eq!(ids, vec![RUN_ID]);
    let explained: String = database
        .read(|connection| {
            Ok(connection.query_row(
                "SELECT group_concat(detail) FROM (EXPLAIN QUERY PLAN SELECT run_id FROM runs WHERE is_final = 0 ORDER BY started_at_ms DESC)",
                [],
                |row| row.get(0),
            )?)
        })
        .unwrap_or_default();
    assert!(
        !explained.contains("SCAN runs") || explained.contains("INDEX"),
        "{explained}"
    );
}

#[test]
fn a_plain_save_keeps_the_native_view_and_status_of_a_daemon_run() {
    let database = StateDb::open_in_memory().unwrap();
    let dir = PathBuf::from("/nonexistent/run-dir");
    let native = NativeColumns {
        status: "waiting_gate".into(),
        is_final: false,
        ended_at: None,
        json: "{\"status\":\"waiting_gate\"}".into(),
    };
    save_in(
        &database,
        &state(RUN_ID, &dir, StageStatus::Pending),
        Some(&native),
    )
    .unwrap();
    let first = revision(&database, RUN_ID).unwrap().unwrap();

    save_in(&database, &state(RUN_ID, &dir, StageStatus::Pending), None).unwrap();

    let record = find(&database, RUN_ID).unwrap().unwrap();
    assert_eq!(record.status, "waiting_gate");
    assert_eq!(record.native.as_deref(), Some(native.json.as_str()));
    assert_eq!(record.revision, first + 1);
}

#[test]
fn the_import_reads_legacy_files_once_and_never_modifies_them() {
    let tree = tempfile::tempdir().unwrap();
    let run_dir = tree.path().join("cheat").join(FEATURE).join(RUN_ID);
    std::fs::create_dir_all(&run_dir).unwrap();
    let good = state(RUN_ID, &run_dir, StageStatus::Success);
    let state_text = serde_json::to_string_pretty(&good).unwrap();
    let native_text = "{\"status\":\"done\",\"endedAt\":\"2026-01-01T01:00:00+00:00\"}";
    std::fs::write(run_dir.join("run-state.json"), &state_text).unwrap();
    std::fs::write(run_dir.join("native-run.json"), native_text).unwrap();
    let broken_dir = tree.path().join("cheat").join(FEATURE).join(OTHER_RUN_ID);
    std::fs::create_dir_all(&broken_dir).unwrap();
    std::fs::write(broken_dir.join("run-state.json"), "{ truncated").unwrap();

    let database = StateDb::open_in_memory().unwrap();
    let report = import_tree(&database, tree.path())
        .unwrap()
        .expect("first import runs");
    assert_eq!(report.runs, 1);
    assert_eq!(report.with_native_view, 1);
    assert_eq!(report.unreadable.len(), 1);
    assert!(import_tree(&database, tree.path()).unwrap().is_none());

    let record = find(&database, RUN_ID).unwrap().unwrap();
    assert!(record.is_final);
    assert_eq!(record.status, "done");
    assert_eq!(record.native.as_deref(), Some(native_text));
    assert_eq!(
        std::fs::read_to_string(run_dir.join("run-state.json")).unwrap(),
        state_text
    );
    assert_eq!(
        std::fs::read_to_string(run_dir.join("native-run.json")).unwrap(),
        native_text
    );
    assert_eq!(
        import_report(&database, tree.path()).unwrap().unwrap(),
        report
    );
}

#[test]
fn a_cli_handle_and_a_daemon_handle_see_each_others_run_writes() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("state.db");
    let cli = StateDb::open(&path).unwrap();
    let daemon = StateDb::open(&path).unwrap();
    let missing_dir = PathBuf::from("/nonexistent/run-dir");
    let native = NativeColumns {
        status: "running".into(),
        is_final: false,
        ended_at: None,
        json: "{\"status\":\"running\"}".into(),
    };

    save_in(
        &daemon,
        &state(RUN_ID, &missing_dir, StageStatus::InProgress),
        Some(&native),
    )
    .unwrap();
    let seen_by_cli = find(&cli, RUN_ID).unwrap().unwrap();
    assert_eq!(seen_by_cli.status, "running");
    let before = revision(&cli, RUN_ID).unwrap().unwrap();

    let mut gated = state(RUN_ID, &missing_dir, StageStatus::InProgress);
    gated.pending_gate = Some("plan".into());
    save_in(&cli, &gated, None).unwrap();

    let unsettled = list_unsettled(&daemon).unwrap();
    assert_eq!(unsettled.len(), 1);
    assert_eq!(unsettled[0].state.pending_gate.as_deref(), Some("plan"));
    assert_eq!(revision(&daemon, RUN_ID).unwrap().unwrap(), before + 1);
}

#[test]
fn a_run_found_final_is_reported_once_by_the_unsettled_listing() {
    let database = StateDb::open_in_memory().unwrap();
    let dir = PathBuf::from("/nonexistent/run-dir");
    let done = NativeColumns {
        status: "done".into(),
        is_final: true,
        ended_at: None,
        json: "{\"status\":\"done\"}".into(),
    };
    save_in(
        &database,
        &state(RUN_ID, &dir, StageStatus::Success),
        Some(&done),
    )
    .unwrap();
    assert_eq!(list_unsettled(&database).unwrap().len(), 1);
    assert!(list_unsettled(&database).unwrap().is_empty());
}

#[test]
fn two_copies_of_a_run_saved_in_turn_keep_each_others_fields() {
    let database = StateDb::open_in_memory().unwrap();
    let dir = PathBuf::from("/nonexistent/run-dir");
    save_in(&database, &state(RUN_ID, &dir, StageStatus::Pending), None).unwrap();
    let mut gate_writer = load_from(&database, RUN_ID).unwrap();
    let mut knowledge_writer = load_from(&database, RUN_ID).unwrap();
    gate_writer.pending_gate = Some("review".into());
    knowledge_writer
        .stage_knowledge
        .insert("plan".into(), "frozen".into());
    save_in(&database, &gate_writer, None).unwrap();
    save_in(&database, &knowledge_writer, None).unwrap();

    let stored = load_from(&database, RUN_ID).unwrap();
    assert_eq!(stored.pending_gate.as_deref(), Some("review"));
    assert_eq!(
        stored.stage_knowledge.get("plan").map(String::as_str),
        Some("frozen")
    );
}

#[test]
fn a_state_built_in_memory_overwrites_like_before() {
    let database = StateDb::open_in_memory().unwrap();
    let dir = PathBuf::from("/nonexistent/run-dir");
    let mut first = state(RUN_ID, &dir, StageStatus::Pending);
    first.pending_gate = Some("review".into());
    save_in(&database, &first, None).unwrap();
    save_in(&database, &state(RUN_ID, &dir, StageStatus::Pending), None).unwrap();
    assert_eq!(load_from(&database, RUN_ID).unwrap().pending_gate, None);
}

#[test]
fn a_missing_tree_writes_no_marker_and_a_later_real_tree_still_imports() {
    let root = tempfile::tempdir().unwrap();
    let tree = root.path().join("Pipelines");
    let database = StateDb::open_in_memory().unwrap();
    let writes = database.io_counts().1;
    assert!(import_tree(&database, &tree).unwrap().is_none());
    assert_eq!(database.io_counts().1, writes);
    assert!(import_report(&database, &tree).unwrap().is_none());

    let run_dir = tree.join("cheat").join(FEATURE).join(RUN_ID);
    std::fs::create_dir_all(&run_dir).unwrap();
    let legacy = serde_json::to_string(&state(RUN_ID, &run_dir, StageStatus::Success)).unwrap();
    let with_unknown = legacy.replacen('{', "{\"future_field\":{\"kept\":true},", 1);
    std::fs::write(run_dir.join("run-state.json"), &with_unknown).unwrap();
    let report = import_tree(&database, &tree).unwrap().unwrap();
    assert_eq!(report.runs, 1);

    let stored: String = database
        .read(|connection| {
            Ok(connection.query_row(
                "SELECT text FROM legacy_documents WHERE kind = 'run' AND key = ?1 AND name = 'run-state.json'",
                [RUN_ID],
                |row| row.get(0),
            )?)
        })
        .unwrap();
    assert_eq!(stored, with_unknown);
}
