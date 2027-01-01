use super::*;
use crate::models::run_journal_entry::RunJournalEntry;
use crate::models::run_state::{StageState, StageStatus};
use crate::run::{import_report, import_tree};
use std::path::PathBuf;

const RUN_ID: &str = "20260101-000000-aaaa";
const OTHER_RUN_ID: &str = "20260102-000000-bbbb";
const FEATURE: &str = "LOC-7";
const REPO: &str = "cheat";
const VERBATIM_RUN_DIR: &str = r"\\?\D:\AIDP\Vault\Pipelines\PixelHood\GH-477\run";
const PLAIN_RUN_DIR: &str = r"D:\AIDP\Vault\Pipelines\PixelHood\GH-477\run";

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
    assert_eq!(unsettled[0].run_id, RUN_ID);
    let stored = find(&daemon, RUN_ID).unwrap().unwrap();
    assert_eq!(stored.state.pending_gate.as_deref(), Some("plan"));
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

fn gate(name: &str) -> crate::models::run_state::GateDecision {
    crate::models::run_state::GateDecision {
        after_stage: name.into(),
        asked_at: None,
        decision: crate::models::enums::gate_decision_kind::GateDecisionKind::Approve,
        notes: None,
    }
}

#[test]
fn an_update_applies_to_the_fresh_row_and_bumps_the_revision_once() {
    let database = StateDb::open_in_memory().unwrap();
    let dir = PathBuf::from("/nonexistent/run-dir");
    save_in(&database, &state(RUN_ID, &dir, StageStatus::Pending), None).unwrap();
    let before = revision(&database, RUN_ID).unwrap().unwrap();
    update(&database, RUN_ID, |fresh| {
        fresh.pending_gate = Some("review".into());
        Ok(())
    })
    .unwrap();
    assert_eq!(revision(&database, RUN_ID).unwrap().unwrap(), before + 1);
    update(&database, RUN_ID, |_| Ok(())).unwrap();
    assert_eq!(revision(&database, RUN_ID).unwrap().unwrap(), before + 1);
    assert!(update(&database, "missing", |_| Ok(())).is_err());
}

#[test]
fn two_writers_appending_to_the_same_lists_keep_both_sides() {
    let database = StateDb::open_in_memory().unwrap();
    let dir = PathBuf::from("/nonexistent/run-dir");
    save_in(&database, &state(RUN_ID, &dir, StageStatus::Pending), None).unwrap();
    update(&database, RUN_ID, |fresh| {
        fresh.gates.push(gate("one"));
        fresh.stages.push(StageState {
            name: "from-cli".into(),
            ..Default::default()
        });
        Ok(())
    })
    .unwrap();
    update(&database, RUN_ID, |fresh| {
        fresh.gates.push(gate("two"));
        fresh.stages.push(StageState {
            name: "from-daemon".into(),
            ..Default::default()
        });
        Ok(())
    })
    .unwrap();
    let stored = load_from(&database, RUN_ID).unwrap();
    let gates: Vec<&str> = stored
        .gates
        .iter()
        .map(|g| g.after_stage.as_str())
        .collect();
    assert_eq!(gates, ["one", "two"]);
    let stages: Vec<&str> = stored.stages.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(stages, ["plan", "from-cli", "from-daemon"]);
}

#[test]
fn a_stale_copy_updated_after_another_writer_keeps_that_writers_changes() {
    let database = StateDb::open_in_memory().unwrap();
    let dir = PathBuf::from("/nonexistent/run-dir");
    save_in(&database, &state(RUN_ID, &dir, StageStatus::Pending), None).unwrap();
    let mut stale = load_from(&database, RUN_ID).unwrap();
    update(&database, RUN_ID, |fresh| {
        fresh.pending_gate = Some("review".into());
        fresh.gates.push(gate("other-writer"));
        Ok(())
    })
    .unwrap();
    let (committed, ()) = update_with(&database, &stale.run_id, |fresh| {
        fresh.stage_knowledge.insert("plan".into(), "frozen".into());
        fresh.gates.push(gate("stale-writer"));
        Ok(())
    })
    .unwrap();
    stale = committed;
    let stored = load_from(&database, RUN_ID).unwrap();
    assert_eq!(stored.pending_gate.as_deref(), Some("review"));
    assert_eq!(stored.stage_knowledge["plan"], "frozen");
    let gates: Vec<&str> = stored
        .gates
        .iter()
        .map(|g| g.after_stage.as_str())
        .collect();
    assert_eq!(gates, ["other-writer", "stale-writer"]);
    assert_eq!(stale.gates.len(), 2);
}

#[test]
fn a_native_update_commits_the_state_and_the_view_together_from_the_fresh_row() {
    let database = StateDb::open_in_memory().unwrap();
    let dir = PathBuf::from("/nonexistent/run-dir");
    let native = |text: &str| NativeColumns {
        status: "running".into(),
        is_final: false,
        ended_at: None,
        json: text.into(),
    };
    save_in(
        &database,
        &state(RUN_ID, &dir, StageStatus::InProgress),
        Some(&native("{\"n\":1}")),
    )
    .unwrap();
    update(&database, RUN_ID, |fresh| {
        fresh.gates.push(gate("cli"));
        Ok(())
    })
    .unwrap();
    let (committed, seen) = update_native(&database, RUN_ID, |fresh, view| {
        assert_eq!(fresh.gates.len(), 1);
        fresh.stages.push(StageState {
            name: "daemon".into(),
            ..Default::default()
        });
        Ok((native("{\"n\":2}"), view.map(str::to_string)))
    })
    .unwrap();
    assert_eq!(seen.as_deref(), Some("{\"n\":1}"));
    assert_eq!(committed.stages.len(), 2);
    let record = find(&database, RUN_ID).unwrap().unwrap();
    assert_eq!(record.native.as_deref(), Some("{\"n\":2}"));
    assert_eq!(record.state.gates.len(), 1);
}

#[test]
fn a_legacy_run_with_verbatim_paths_is_imported_with_plain_paths() {
    let tree = tempfile::tempdir().unwrap();
    let run_dir = tree.path().join(REPO).join(FEATURE).join(RUN_ID);
    std::fs::create_dir_all(&run_dir).unwrap();
    let mut legacy = state(RUN_ID, &run_dir, StageStatus::Success);
    legacy.run_dir = PathBuf::from(VERBATIM_RUN_DIR);
    legacy.workspace_root = PathBuf::from(VERBATIM_RUN_DIR);
    legacy.vault_root = Some(PathBuf::from(VERBATIM_RUN_DIR));
    legacy.stages[0].stage_dir = PathBuf::from(VERBATIM_RUN_DIR);
    std::fs::write(
        run_dir.join("run-state.json"),
        serde_json::to_string(&legacy).unwrap(),
    )
    .unwrap();
    let database = StateDb::open_in_memory().unwrap();

    import_tree(&database, tree.path()).unwrap().unwrap();

    let imported = find(&database, RUN_ID).unwrap().unwrap().state;
    let plain = PathBuf::from(PLAIN_RUN_DIR);
    assert_eq!(imported.run_dir, plain);
    assert_eq!(imported.workspace_root, plain);
    assert_eq!(imported.vault_root, Some(plain.clone()));
    assert_eq!(imported.stages[0].stage_dir, plain);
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

#[test]
fn an_import_interrupted_between_batches_resumes_without_duplicating() {
    let root = tempfile::tempdir().unwrap();
    let tree = root.path().join("Pipelines");
    let database = StateDb::open_in_memory().unwrap();
    let ids: Vec<String> = (0..7)
        .map(|index| format!("20260101-00000{index}-aaaa"))
        .collect();
    for run_id in &ids {
        let run_dir = tree.join(REPO).join(FEATURE).join(run_id);
        std::fs::create_dir_all(&run_dir).unwrap();
        let legacy = serde_json::to_string(&state(run_id, &run_dir, StageStatus::Success)).unwrap();
        std::fs::write(run_dir.join("run-state.json"), legacy).unwrap();
    }
    let bad_dir = tree.join(REPO).join(FEATURE).join("20260101-000009-bad");
    std::fs::create_dir_all(&bad_dir).unwrap();
    std::fs::write(bad_dir.join("run-state.json"), "{ not json").unwrap();

    let interrupted =
        crate::run::import::import_tree_in_batches(&database, &tree, 3, Some(2)).unwrap();
    assert!(interrupted.is_none());
    assert_eq!(count(&database, None).unwrap(), 6);
    assert!(import_report(&database, &tree).unwrap().is_none());

    let report = crate::run::import::import_tree_in_batches(&database, &tree, 3, None)
        .unwrap()
        .unwrap();
    assert_eq!(report.already_present, 0);
    assert_eq!(report.runs, 7);
    assert_eq!(report.unreadable.len(), 1);
    assert_eq!(count(&database, None).unwrap(), 7);
    let documents: i64 = database
        .read(|connection| {
            Ok(
                connection.query_row("SELECT COUNT(*) FROM legacy_documents", [], |row| {
                    row.get(0)
                })?,
            )
        })
        .unwrap();
    assert_eq!(documents, 7);
    assert!(import_tree(&database, &tree).unwrap().is_none());
}

#[test]
fn creating_a_run_never_replaces_an_existing_one() {
    let database = StateDb::open_in_memory().unwrap();
    let dir = PathBuf::from("/nonexistent/run-dir");
    create_in(&database, &state(RUN_ID, &dir, StageStatus::Success), None).unwrap();
    let mut other = state(RUN_ID, &dir, StageStatus::Pending);
    other.feature = Some("LOC-99".into());
    let refusal = create_in(&database, &other, None).err().unwrap();
    assert!(matches!(
        refusal.downcast_ref::<RunError>(),
        Some(RunError::Conflict(_))
    ));
    let kept = load_from(&database, RUN_ID).unwrap();
    assert_eq!(kept.feature.as_deref(), Some(FEATURE));
    assert_eq!(revision(&database, RUN_ID).unwrap(), Some(1));
}

fn legacy_tree(root: &Path, ids: &[&str]) -> PathBuf {
    let tree = root.join("Pipelines");
    for run_id in ids {
        let run_dir = tree.join(REPO).join(FEATURE).join(run_id);
        std::fs::create_dir_all(&run_dir).unwrap();
        let legacy = serde_json::to_string(&state(run_id, &run_dir, StageStatus::Success)).unwrap();
        std::fs::write(run_dir.join("run-state.json"), legacy).unwrap();
    }
    tree
}

fn execute(database: &StateDb, sql: &'static str) {
    database
        .write(|transaction| Ok(transaction.execute_batch(sql)?))
        .unwrap();
}

#[test]
fn an_unreadable_stored_run_is_reported_not_missing() {
    let database = StateDb::open_in_memory().unwrap();
    let root = tempfile::tempdir().unwrap();
    create_in(
        &database,
        &state(RUN_ID, root.path(), StageStatus::Pending),
        None,
    )
    .unwrap();
    execute(&database, "UPDATE runs SET data = '1'");
    let error = load_from(&database, RUN_ID).unwrap_err().to_string();
    assert!(
        error.starts_with("unreadable stored run 20260101-000000-aaaa: parsing a stored run state"),
        "{error}"
    );
    assert!(find_by_dir(&database, root.path()).is_err());
    assert!(list(&database, &RunFilter::default()).unwrap().is_empty());
}

#[test]
fn a_run_whose_row_cannot_be_written_is_counted_and_skipped_and_the_batch_commits() {
    let root = tempfile::tempdir().unwrap();
    let tree = legacy_tree(root.path(), &[RUN_ID, OTHER_RUN_ID]);
    let database = StateDb::open_in_memory().unwrap();
    execute(
        &database,
        "CREATE TRIGGER refuse BEFORE INSERT ON runs WHEN new.run_id = '20260102-000000-bbbb' BEGIN SELECT RAISE(ABORT, 'refused row'); END",
    );
    let report = import_tree(&database, &tree).unwrap().unwrap();
    assert_eq!(report.runs, 1);
    assert_eq!(report.unreadable.len(), 1);
    assert!(report.unreadable[0].error.contains("refused row"));
    assert!(load_from(&database, RUN_ID).is_ok());
    assert!(import_tree(&database, &tree).unwrap().is_none());
}

#[test]
fn an_import_failing_the_same_way_three_times_is_given_up_until_an_explicit_retry() {
    let root = tempfile::tempdir().unwrap();
    let tree = legacy_tree(root.path(), &[RUN_ID]);
    let database = StateDb::open_in_memory().unwrap();
    execute(
        &database,
        "CREATE TRIGGER no_marker BEFORE INSERT ON meta WHEN new.key LIKE 'runs_imported:%' BEGIN SELECT RAISE(ABORT, 'no marker'); END",
    );
    for _ in 0..aidp_state::models::constants::import_state::FAILURE_LIMIT {
        assert!(import_tree(&database, &tree).is_err());
    }
    let given_up = aidp_state::import_state::failures(&database).unwrap();
    assert_eq!(given_up.len(), 1);
    assert!(given_up[0].kind.starts_with("runs:"));
    assert!(import_tree(&database, &tree).unwrap().is_none());

    execute(&database, "DROP TRIGGER no_marker");
    assert!(import_tree(&database, &tree).unwrap().is_none());
    assert_eq!(
        aidp_state::import_state::clear_failures(&database).unwrap(),
        1
    );
    let report = import_tree(&database, &tree).unwrap().unwrap();
    assert_eq!(report.runs + report.already_present, 1);
    assert!(aidp_state::import_state::failures(&database)
        .unwrap()
        .is_empty());
}

const OLD_VAULT_ROOT: &str = r"D:\AIDP\Vault";
const OLD_VAULT_RUN_DIR: &str = r"D:\AIDP\Vault\Pipelines\PixelHood\GH-477\run";
const RUN_SUFFIX: &str = r"\Pipelines\PixelHood\GH-477\run";

#[test]
fn an_imported_run_of_another_vault_is_rebased_onto_the_current_vault() {
    let vault = tempfile::tempdir().unwrap();
    let tree = vault.path().join(aidp_util::names::PIPELINES_DIR);
    let run_dir = tree.join(REPO).join(FEATURE).join(RUN_ID);
    std::fs::create_dir_all(&run_dir).unwrap();
    let mut legacy = state(RUN_ID, &run_dir, StageStatus::Success);
    legacy.run_dir = PathBuf::from(OLD_VAULT_RUN_DIR);
    legacy.vault_root = Some(PathBuf::from(OLD_VAULT_ROOT));
    legacy.stages[0].stage_dir = PathBuf::from(format!(r"{OLD_VAULT_RUN_DIR}\plan"));
    std::fs::write(
        run_dir.join("run-state.json"),
        serde_json::to_string(&legacy).unwrap(),
    )
    .unwrap();
    let database = StateDb::open_in_memory().unwrap();

    import_tree(&database, &tree).unwrap().unwrap();

    let imported = find(&database, RUN_ID).unwrap().unwrap().state;
    let current = vault.path().display().to_string();
    assert_eq!(
        imported.run_dir,
        PathBuf::from(format!("{current}{RUN_SUFFIX}"))
    );
    assert_eq!(imported.vault_root, Some(PathBuf::from(&current)));
    assert_eq!(
        imported.stages[0].stage_dir,
        PathBuf::from(format!(r"{current}{RUN_SUFFIX}\plan"))
    );
}

const JOURNAL_ROWS: &str =
    "SELECT kind, entity, seq, event, to_state FROM transitions ORDER BY kind, entity, seq";
const SELECT_NUM: &str = "SELECT num FROM runs WHERE run_id = ?1";
const STAGE_STATUSES: &str =
    "SELECT stage, status FROM run_stages WHERE run_id = ?1 ORDER BY position";

fn native_view(text: &str) -> NativeColumns {
    NativeColumns {
        status: "running".into(),
        is_final: false,
        ended_at: None,
        json: text.into(),
    }
}

fn two_stage_state(dir: &Path) -> RunState {
    let mut run = state(RUN_ID, dir, StageStatus::Pending);
    run.stages = ["plan", "build"]
        .map(|name| StageState {
            name: name.into(),
            ..Default::default()
        })
        .to_vec();
    run
}

#[test]
fn an_unchanged_native_update_writes_no_row_and_changed_stage_rows_follow_the_state() {
    let database = StateDb::open_in_memory().unwrap();
    let dir = PathBuf::from("/nonexistent/run-dir");
    save_in(&database, &two_stage_state(&dir), Some(&native_view("{}"))).unwrap();
    let revision = find(&database, RUN_ID).unwrap().unwrap().revision;
    update_native(&database, RUN_ID, |_, _| Ok((native_view("{}"), ()))).unwrap();
    assert_eq!(find(&database, RUN_ID).unwrap().unwrap().revision, revision);

    update_native(&database, RUN_ID, |fresh, _| {
        fresh.stages[1].status = StageStatus::Success;
        Ok((native_view("{}"), ()))
    })
    .unwrap();
    assert_eq!(
        find(&database, RUN_ID).unwrap().unwrap().revision,
        revision + 1
    );
    update_native(&database, RUN_ID, |fresh, _| {
        fresh.stages.remove(0);
        Ok((native_view("{}"), ()))
    })
    .unwrap();
    let stages: Vec<(String, String)> = database
        .read(|connection| {
            let mut select = connection.prepare(STAGE_STATUSES)?;
            let rows = select.query_map([RUN_ID], |row| Ok((row.get(0)?, row.get(1)?)))?;
            Ok(rows.collect::<rusqlite::Result<_>>()?)
        })
        .unwrap();
    assert_eq!(stages, [("build".to_string(), "success".to_string())]);
}

#[test]
fn a_journaled_update_appends_run_and_stage_rows_in_the_same_transaction() {
    let database = StateDb::open_in_memory().unwrap();
    let dir = PathBuf::from("/nonexistent/run-dir");
    save_in(&database, &two_stage_state(&dir), Some(&native_view("{}"))).unwrap();
    for to_state in [2, 3] {
        update_native_journaled(&database, RUN_ID, |_, _, journal| {
            journal.push(RunJournalEntry {
                stage_row: None,
                event: 1,
                to_state,
            });
            journal.push(RunJournalEntry {
                stage_row: Some(1),
                event: 4,
                to_state,
            });
            Ok((native_view("{}"), ()))
        })
        .unwrap();
    }
    let failed = update_native_journaled::<()>(&database, RUN_ID, |_, _, journal| {
        journal.push(RunJournalEntry {
            stage_row: None,
            event: 9,
            to_state: 9,
        });
        anyhow::bail!("refused")
    });
    assert!(failed.is_err());
    let rows: Vec<(i64, i64, i64, i64, i64)> = database
        .read(|connection| {
            let mut select = connection.prepare(JOURNAL_ROWS)?;
            let rows = select.query_map([], |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                ))
            })?;
            Ok(rows.collect::<rusqlite::Result<_>>()?)
        })
        .unwrap();
    let num: i64 = database
        .read(|connection| Ok(connection.query_row(SELECT_NUM, [RUN_ID], |row| row.get(0))?))
        .unwrap();
    let stage_entity = num * STAGE_JOURNAL_STRIDE + 1;
    assert_eq!(
        rows,
        [
            (TRANSITION_KIND_RUN, num, 1, 1, 2),
            (TRANSITION_KIND_RUN, num, 2, 1, 3),
            (TRANSITION_KIND_STAGE, stage_entity, 1, 4, 2),
            (TRANSITION_KIND_STAGE, stage_entity, 2, 4, 3),
        ]
    );
}

const LAUNCH_REQUEST: &str =
    r#"{"projectId":"p","templateId":"dev","inputs":{"prompt":"launch text"}}"#;
const OLD_RUN_ID: &str = "20250101-000000-cccc";

fn native_with_request(run_id: &str, status: &str, is_final: bool, marker: u32) -> NativeColumns {
    NativeColumns {
        status: status.into(),
        is_final,
        ended_at: is_final.then(|| "2026-01-05T00:00:00+00:00".to_string()),
        json: format!(
            "{{\"runId\":\"{run_id}\",\"status\":\"{status}\",\"marker\":{marker},\"request\":{LAUNCH_REQUEST}}}"
        ),
    }
}

fn heavy_state(run_id: &str, dir: &Path, status: StageStatus) -> RunState {
    let mut run = state(run_id, dir, status);
    run.inputs
        .insert("prompt".into(), serde_json::json!("x".repeat(2000)));
    run.plan = vec![vec!["plan".into()], vec!["build".into()]];
    run.init_warnings = vec!["warned".into()];
    run.repo = Some(REPO.into());
    run.started_at = "2026-01-01T00:00:00+00:00".into();
    run
}

fn json_of(text: Option<&str>) -> serde_json::Value {
    serde_json::from_str(text.unwrap()).unwrap()
}

#[test]
fn every_listing_returns_the_stored_runs_with_their_views_and_columns() {
    let database = StateDb::open_in_memory().unwrap();
    let dir = PathBuf::from("/nonexistent/run-dir");
    let fixed = [
        (OLD_RUN_ID, "done", true, StageStatus::Success),
        (RUN_ID, "running", false, StageStatus::InProgress),
        (OTHER_RUN_ID, "cancelled", true, StageStatus::Cancel),
    ];
    let mut originals = BTreeMap::new();
    for (index, (run_id, status, is_final, stage)) in fixed.into_iter().enumerate() {
        let mut run = heavy_state(run_id, &dir, stage);
        run.started_at = format!("2026-01-0{}T00:00:00+00:00", index + 1);
        let native = native_with_request(run_id, status, is_final, 7);
        save_in(&database, &run, Some(&native)).unwrap();
        originals.insert(run_id, (run, native));
    }
    for (run_id, (run, native)) in &originals {
        let found = find(&database, run_id).unwrap().unwrap();
        assert_eq!(
            serde_json::to_value(&found.state).unwrap(),
            serde_json::to_value(run).unwrap()
        );
        assert_eq!(
            json_of(found.native.as_deref()),
            json_of(Some(&native.json))
        );
        assert_eq!(found.status, native.status);
        assert_eq!(found.is_final, native.is_final);
    }
    let listed = list(
        &database,
        &RunFilter {
            repo: Some(REPO.into()),
            ..RunFilter::default()
        },
    )
    .unwrap();
    let order: Vec<&str> = listed.iter().map(|r| r.state.run_id.as_str()).collect();
    assert_eq!(order, [OTHER_RUN_ID, RUN_ID, OLD_RUN_ID]);
    for record in &listed {
        let (run, native) = &originals[record.state.run_id.as_str()];
        assert_eq!(
            serde_json::to_value(&record.state).unwrap(),
            serde_json::to_value(run).unwrap()
        );
        assert_eq!(
            json_of(record.native.as_deref()),
            json_of(Some(&native.json))
        );
    }
    let unsettled = list_unsettled(&database).unwrap();
    let views: Vec<serde_json::Value> = unsettled
        .iter()
        .map(|record| json_of(record.native.as_deref()))
        .collect();
    let ids: Vec<&str> = views
        .iter()
        .map(|view| view["runId"].as_str().unwrap())
        .collect();
    assert_eq!(ids, [OTHER_RUN_ID, RUN_ID, OLD_RUN_ID]);
    assert_eq!(views[1]["request"]["templateId"], "dev");
    let ended = list_ended_since(&database, REPO, 0, 10).unwrap();
    let ended_ids: Vec<String> = ended
        .iter()
        .map(|record| {
            json_of(record.native.as_deref())["runId"]
                .as_str()
                .unwrap()
                .to_string()
        })
        .collect();
    assert_eq!(ended_ids.len(), 2);
    assert!(
        ended_ids.contains(&OLD_RUN_ID.to_string())
            && ended_ids.contains(&OTHER_RUN_ID.to_string())
    );
    assert_eq!(
        ended[0]
            .native
            .as_deref()
            .map(|text| json_of(Some(text))["request"]["projectId"].clone()),
        Some(serde_json::json!("p"))
    );
}

const RUNS_BYTES_PROBE: &str = "CREATE TEMP TABLE runs_log (tbl TEXT NOT NULL, bytes INTEGER NOT NULL); \
CREATE TEMP TRIGGER runs_log_insert AFTER INSERT ON main.runs BEGIN INSERT INTO runs_log VALUES ('runs', length(CAST(new.data AS BLOB)) + COALESCE(length(CAST(new.native AS BLOB)), 0)); END; \
CREATE TEMP TRIGGER runs_log_update AFTER UPDATE ON main.runs BEGIN INSERT INTO runs_log VALUES ('runs', length(CAST(new.data AS BLOB)) + COALESCE(length(CAST(new.native AS BLOB)), 0)); END";
const RUNS_BYTES_REPORT: &str = "SELECT COUNT(*), COALESCE(SUM(bytes), 0) FROM runs_log";

#[test]
fn a_native_run_with_launch_data_writes_few_bytes_to_the_runs_table_per_stage_change() {
    let database = StateDb::open_in_memory().unwrap();
    let dir = PathBuf::from("/nonexistent/run-dir");
    let mut run = heavy_state(RUN_ID, &dir, StageStatus::Pending);
    run.stages = (0..6)
        .map(|index| StageState {
            name: format!("stage{index}"),
            ..Default::default()
        })
        .collect();
    let launch = format!(
        "{{\"runId\":\"{RUN_ID}\",\"status\":\"running\",\"request\":{{\"projectId\":\"p\",\"templateId\":\"dev\",\"inputs\":{{\"prompt\":\"{}\"}}}}}}",
        "y".repeat(8000)
    );
    save_in(
        &database,
        &run,
        Some(&NativeColumns {
            status: "running".into(),
            is_final: false,
            ended_at: None,
            json: launch.clone(),
        }),
    )
    .unwrap();
    database
        .write(|transaction| Ok(transaction.execute_batch(RUNS_BYTES_PROBE)?))
        .unwrap();
    for index in 0..6 {
        update_native(&database, RUN_ID, |fresh, view| {
            fresh.stages[index].status = StageStatus::Success;
            let mut next = json_of(view);
            next["done"] = serde_json::json!(index);
            Ok((
                NativeColumns {
                    status: "running".into(),
                    is_final: false,
                    ended_at: None,
                    json: next.to_string(),
                },
                (),
            ))
        })
        .unwrap();
    }
    let (writes, bytes): (i64, i64) =
        database
            .read_writer(|connection| {
                Ok(connection
                    .query_row(RUNS_BYTES_REPORT, [], |row| Ok((row.get(0)?, row.get(1)?)))?)
            })
            .unwrap();

    assert_eq!(writes, 6);
    assert!(bytes < 8000, "{bytes} bytes written to runs");
    let found = find(&database, RUN_ID).unwrap().unwrap();
    assert_eq!(
        json_of(found.native.as_deref())["request"]["inputs"]["prompt"],
        "y".repeat(8000)
    );
    assert_eq!(
        found.state.inputs["prompt"],
        serde_json::json!("x".repeat(2000))
    );
}

const HOT_TEXT: &str = "SELECT data, native FROM runs WHERE run_id = ?1";
const COLD_ROWS: &str = "SELECT COUNT(*) FROM run_cold";
const COLD_TEXT: &str =
    "SELECT request, state FROM run_cold c JOIN runs r ON r.num = c.run WHERE r.run_id = ?1";

fn hot_text(database: &StateDb, run_id: &str) -> (String, Option<String>) {
    database
        .read(|connection| {
            Ok(connection.query_row(HOT_TEXT, [run_id], |row| Ok((row.get(0)?, row.get(1)?)))?)
        })
        .unwrap()
}

#[test]
fn the_launch_data_sits_in_the_cold_row_and_never_in_the_hot_columns() {
    let database = StateDb::open_in_memory().unwrap();
    let dir = PathBuf::from("/nonexistent/run-dir");
    let run = heavy_state(RUN_ID, &dir, StageStatus::Pending);
    let native = native_with_request(RUN_ID, "running", false, 1);
    save_in(&database, &run, Some(&native)).unwrap();

    let (data, hot_native) = hot_text(&database, RUN_ID);
    for cold_key in ["\"inputs\"", "\"plan\":[[", "\"init_warnings\""] {
        assert!(!data.contains(cold_key), "{cold_key} stayed hot: {data}");
    }
    assert!(!hot_native.unwrap().contains("launch text"));
    let (request, state): (String, String) = database
        .read(|connection| {
            Ok(connection.query_row(COLD_TEXT, [RUN_ID], |row| Ok((row.get(0)?, row.get(1)?)))?)
        })
        .unwrap();
    assert_eq!(json_of(Some(&request)), json_of(Some(LAUNCH_REQUEST)));
    assert_eq!(json_of(Some(&state))["init_warnings"][0], "warned");
}

#[test]
fn a_plain_save_and_a_stage_change_keep_the_cold_request_and_write_it_once() {
    let database = StateDb::open_in_memory().unwrap();
    let dir = PathBuf::from("/nonexistent/run-dir");
    let run = heavy_state(RUN_ID, &dir, StageStatus::Pending);
    save_in(
        &database,
        &run,
        Some(&native_with_request(RUN_ID, "running", false, 1)),
    )
    .unwrap();
    database
        .write(|transaction| {
            transaction.execute_batch(
                "CREATE TEMP TABLE cold_writes (n INTEGER); CREATE TEMP TRIGGER cold_updated AFTER UPDATE ON main.run_cold BEGIN INSERT INTO cold_writes VALUES (1); END",
            )?;
            Ok(())
        })
        .unwrap();
    save_in(&database, &run, None).unwrap();
    update_native(&database, RUN_ID, |fresh, view| {
        fresh.stages[0].status = StageStatus::Success;
        let mut next = json_of(view);
        next["marker"] = serde_json::json!(2);
        Ok((
            NativeColumns {
                json: next.to_string(),
                ..native_with_request(RUN_ID, "running", false, 2)
            },
            (),
        ))
    })
    .unwrap();
    let writes: i64 = database
        .read_writer(|connection| {
            Ok(connection.query_row("SELECT COUNT(*) FROM cold_writes", [], |row| row.get(0))?)
        })
        .unwrap();
    assert_eq!(writes, 0);
    let record = find(&database, RUN_ID).unwrap().unwrap();
    let view = json_of(record.native.as_deref());
    assert_eq!(view["marker"], 2);
    assert_eq!(view["request"], json_of(Some(LAUNCH_REQUEST)));
    assert_eq!(record.state.stages[0].status, StageStatus::Success);
    assert_eq!(record.state.plan, run.plan);
    assert_eq!(record.state.inputs, run.inputs);
}

#[test]
fn a_changed_request_or_a_late_snapshot_rewrites_the_cold_row_and_deleting_a_run_drops_it() {
    let database = StateDb::open_in_memory().unwrap();
    let dir = PathBuf::from("/nonexistent/run-dir");
    save_in(
        &database,
        &heavy_state(RUN_ID, &dir, StageStatus::Pending),
        Some(&native_with_request(RUN_ID, "running", false, 1)),
    )
    .unwrap();
    update_native(&database, RUN_ID, |fresh, view| {
        fresh.knowledge_snapshot = Some(Default::default());
        fresh.knowledge_snapshot.as_mut().unwrap().entries = vec!["note.md".into()];
        let next = json_of(view).to_string().replace("\"dev\"", "\"changed\"");
        Ok((
            NativeColumns {
                json: next,
                ..native_with_request(RUN_ID, "running", false, 1)
            },
            (),
        ))
    })
    .unwrap();
    let record = find(&database, RUN_ID).unwrap().unwrap();
    assert_eq!(
        json_of(record.native.as_deref())["request"]["templateId"],
        "changed"
    );
    assert_eq!(
        record.state.knowledge_snapshot.unwrap().entries,
        ["note.md"]
    );
    database
        .write(|transaction| {
            Ok(transaction.execute("DELETE FROM runs WHERE run_id = ?1", [RUN_ID])?)
        })
        .unwrap();
    let rows: i64 = database
        .read(|connection| Ok(connection.query_row(COLD_ROWS, [], |row| row.get(0))?))
        .unwrap();
    assert_eq!(rows, 0);
}

#[test]
fn a_run_is_found_by_its_client_request_id_without_the_others() {
    let database = StateDb::open_in_memory().unwrap();
    let dir = PathBuf::from("/nonexistent/run-dir");
    let view = native_view("{\"request\":{\"clientRequestId\":\"ada-1\"}}");
    save_in(
        &database,
        &state(RUN_ID, &dir, StageStatus::Pending),
        Some(&view),
    )
    .unwrap();
    let found = find_by_client_request_id(&database, "ada-1").unwrap();
    assert_eq!(found.unwrap().run_id, RUN_ID);
    assert!(find_by_client_request_id(&database, "ada-2")
        .unwrap()
        .is_none());
}

#[test]
fn a_summary_listing_reads_no_state_document_and_still_shows_the_run() {
    let database = StateDb::open_in_memory().unwrap();
    let dir = PathBuf::from("/nonexistent/run-dir");
    save_in(
        &database,
        &heavy_state(RUN_ID, &dir, StageStatus::Pending),
        Some(&native_with_request(RUN_ID, "running", false, 1)),
    )
    .unwrap();
    database
        .write(|transaction| Ok(transaction.execute("UPDATE runs SET data = 'not json'", [])?))
        .unwrap();
    assert!(list(&database, &RunFilter::default()).unwrap().is_empty());
    let summaries = list_summaries(&database, &RunFilter::default()).unwrap();
    assert_eq!(summaries.len(), 1);
    assert_eq!(summaries[0].run_id, RUN_ID);
    assert_eq!(summaries[0].status, "running");
    assert_eq!(
        json_of(summaries[0].native.as_deref())["request"]["templateId"],
        "dev"
    );
    assert_eq!(
        find_summary(&database, RUN_ID).unwrap().unwrap().run_id,
        RUN_ID
    );
}

fn reversed_keys(text: &str, extra_null: Option<&str>) -> String {
    let serde_json::Value::Object(mut members) = serde_json::from_str(text).unwrap() else {
        panic!("not an object");
    };
    if let Some(key) = extra_null {
        members.insert(key.into(), serde_json::Value::Null);
    }
    let parts: Vec<String> = members
        .iter()
        .rev()
        .map(|(key, value)| format!("{}:{value}", serde_json::to_string(key).unwrap()))
        .collect();
    format!("{{{}}}", parts.join(","))
}

fn as_migrated(database: &StateDb) {
    let (data, native) = hot_text(database, RUN_ID);
    let (request, state): (String, String) = database
        .read(|connection| {
            Ok(connection.query_row(COLD_TEXT, [RUN_ID], |row| Ok((row.get(0)?, row.get(1)?)))?)
        })
        .unwrap();
    database
        .write(|transaction| {
            transaction.execute(
                "UPDATE runs SET data = ?2, native = ?3 WHERE run_id = ?1",
                params![RUN_ID, reversed_keys(&data, None), reversed_keys(&native.unwrap(), None)],
            )?;
            transaction.execute(
                "UPDATE run_cold SET request = ?2, state = ?3 WHERE run = (SELECT num FROM runs WHERE run_id = ?1)",
                params![RUN_ID, reversed_keys(&request, None), reversed_keys(&state, Some("knowledge_graph"))],
            )?;
            Ok(())
        })
        .unwrap();
}

fn stored_texts(database: &StateDb) -> (i64, (String, Option<String>), (String, String)) {
    let revision = revision(database, RUN_ID).unwrap().unwrap();
    let cold = database
        .read(|connection| {
            Ok(connection.query_row(COLD_TEXT, [RUN_ID], |row| Ok((row.get(0)?, row.get(1)?)))?)
        })
        .unwrap();
    (revision, hot_text(database, RUN_ID), cold)
}

#[test]
fn a_no_op_touch_of_a_migrated_row_writes_nothing_and_a_stage_change_keeps_its_cold_texts() {
    let database = StateDb::open_in_memory().unwrap();
    let dir = PathBuf::from("/nonexistent/run-dir");
    let run = heavy_state(RUN_ID, &dir, StageStatus::Pending);
    save_in(
        &database,
        &run,
        Some(&native_with_request(RUN_ID, "running", false, 1)),
    )
    .unwrap();
    as_migrated(&database);
    let before = stored_texts(&database);

    update_native(&database, RUN_ID, |_, view| {
        Ok((
            NativeColumns {
                json: view.unwrap().to_string(),
                ..native_with_request(RUN_ID, "running", false, 1)
            },
            (),
        ))
    })
    .unwrap();
    update(&database, RUN_ID, |_| Ok(())).unwrap();
    assert_eq!(stored_texts(&database), before);

    update_native(&database, RUN_ID, |fresh, view| {
        fresh.stages[0].status = StageStatus::Success;
        Ok((
            NativeColumns {
                json: view.unwrap().to_string(),
                ..native_with_request(RUN_ID, "running", false, 1)
            },
            (),
        ))
    })
    .unwrap();
    let after = stored_texts(&database);
    assert_eq!(after.0, before.0 + 1);
    assert_eq!(after.2, before.2);
}

#[test]
fn a_run_directory_is_not_guessed_when_the_stored_state_cannot_be_read() {
    let root = tempfile::tempdir().unwrap();
    let _isolated = aidp_state::vault_binding::IsolatedState::bind(root.path()).unwrap();
    let (database, _) = aidp_state::vault_binding::resolve_for_vault(root.path()).unwrap();
    create_in(
        &database,
        &state(RUN_ID, root.path(), StageStatus::Pending),
        None,
    )
    .unwrap();
    execute(&database, "UPDATE runs SET data = '1'");

    assert!(run_dir_for_in(None, root.path(), RUN_ID).is_err());
}

#[test]
fn the_import_lists_a_native_view_it_cannot_use_and_warns_about_a_corrupted_report() {
    let tree = tempfile::tempdir().unwrap();
    let run_dir = tree.path().join("cheat").join(FEATURE).join(RUN_ID);
    std::fs::create_dir_all(&run_dir).unwrap();
    let good = state(RUN_ID, &run_dir, StageStatus::Success);
    std::fs::write(
        run_dir.join("run-state.json"),
        serde_json::to_string(&good).unwrap(),
    )
    .unwrap();
    std::fs::write(run_dir.join("native-run.json"), "{ truncated").unwrap();

    let database = StateDb::open_in_memory().unwrap();
    let report = import_tree(&database, tree.path())
        .unwrap()
        .expect("first import runs");
    assert_eq!(report.runs, 1);
    assert_eq!(report.with_native_view, 0);
    assert_eq!(report.unreadable.len(), 1);
    assert!(report.unreadable[0].path.ends_with("native-run.json"));

    execute(&database, "UPDATE meta SET value = '{'");
    let logs = crate::captured_logs::logs_of(|| {
        assert!(import_report(&database, tree.path()).unwrap().is_none());
    });
    assert!(logs.contains("unreadable stored import document ignored"));
}
