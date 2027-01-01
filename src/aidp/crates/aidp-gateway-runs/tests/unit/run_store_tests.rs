use super::*;
use aidp_core::models::constants::run_sql::{
    STAGE_JOURNAL_STRIDE, TRANSITION_KIND_RUN, TRANSITION_KIND_STAGE,
};
use aidp_core::models::run_state::GateDecision;
use aidp_core::models::{enums::gate_decision_kind::GateDecisionKind, run_state::StageState};

const RUN_ID: &str = "20260101-000000-0000";
const PLAN: &str = "plan";
const BUILD: &str = "build";

fn gate(stage: &str) -> GateDecision {
    GateDecision {
        after_stage: stage.into(),
        asked_at: None,
        decision: GateDecisionKind::Approve,
        notes: None,
    }
}

fn store(root: &std::path::Path) -> (RunStore, Arc<StateDb>) {
    let state = RunState {
        run_id: RUN_ID.into(),
        pipeline_id: "p".into(),
        workspace_root: root.join("workspace"),
        run_dir: root.join("run"),
        started_at: "2026-01-01T00:00:00Z".into(),
        stages: [PLAN, BUILD]
            .map(|name| StageState {
                name: name.into(),
                ..Default::default()
            })
            .to_vec(),
        ..Default::default()
    };
    std::fs::create_dir_all(&state.workspace_root).unwrap();
    let database = run::database_for(None, &state.workspace_root).unwrap();
    let workspace = state.workspace_root.clone();
    let store = RunStore::create_in(
        database.clone(),
        state,
        &StartNativeRun::default(),
        workspace,
    )
    .unwrap();
    (store, database)
}

fn cli_loads_the_run(database: &StateDb) -> RunState {
    run::load_from(database, RUN_ID).unwrap()
}

#[test]
fn a_cli_gate_decision_between_two_daemon_persists_survives_both() {
    let root = aidp_testkit::temp_workspace::bound_tempdir();
    let (store, database) = store(root.path());
    store.begin(PLAN).unwrap();

    let mut from_cli = cli_loads_the_run(&database);
    run::update_state(&mut from_cli, |fresh| {
        fresh.gates.push(gate("review"));
        fresh.pending_gate = Some("review".into());
        Ok(())
    })
    .unwrap();

    store.begin(BUILD).unwrap();
    store.skip(PLAN, "not needed").unwrap();

    let stored = cli_loads_the_run(&database);
    assert_eq!(stored.gates.len(), 1);
    assert_eq!(stored.pending_gate.as_deref(), Some("review"));
    assert_eq!(stored.stages[1].status, StageStatus::InProgress);
    assert_eq!(stored.stages[0].status, StageStatus::Skipped);
    assert_eq!(store.state().gates.len(), 1);
}

#[test]
fn the_daemon_and_the_cli_both_append_to_the_same_lists() {
    let root = aidp_testkit::temp_workspace::bound_tempdir();
    let (store, database) = store(root.path());

    let mut from_cli = cli_loads_the_run(&database);
    run::update_state(&mut from_cli, |fresh| {
        fresh.gates.push(gate("from-cli"));
        fresh.stages.push(StageState {
            name: "from-cli".into(),
            ..Default::default()
        });
        Ok(())
    })
    .unwrap();
    store.approve_gate("from-daemon").unwrap();

    let stored = cli_loads_the_run(&database);
    let gates: Vec<&str> = stored
        .gates
        .iter()
        .map(|g| g.after_stage.as_str())
        .collect();
    assert_eq!(gates, ["from-cli", "from-daemon"]);
    assert_eq!(stored.stages.len(), 3);
    assert_eq!(store.state().stages.len(), 3);
}

#[test]
fn a_stale_in_memory_copy_never_overwrites_a_later_write_of_the_same_or_another_field() {
    let root = aidp_testkit::temp_workspace::bound_tempdir();
    let (store, database) = store(root.path());
    assert!(store.state().gates.is_empty());

    let mut from_cli = cli_loads_the_run(&database);
    run::update_state(&mut from_cli, |fresh| {
        fresh.gates.push(gate("review"));
        fresh.workflow_run_id = Some("workflow-1".into());
        Ok(())
    })
    .unwrap();

    store.set_loop_iteration("container", 2, &[]).unwrap();
    store.approve_gate("other").unwrap();

    let stored = cli_loads_the_run(&database);
    assert_eq!(stored.workflow_run_id.as_deref(), Some("workflow-1"));
    assert_eq!(stored.loops["container"].iter, 2);
    let gates: Vec<&str> = stored
        .gates
        .iter()
        .map(|g| g.after_stage.as_str())
        .collect();
    assert_eq!(gates, ["review", "other"]);
}

#[test]
fn the_view_is_read_fresh_too() {
    let root = aidp_testkit::temp_workspace::bound_tempdir();
    let (store, database) = store(root.path());
    let rival = RunStore::open(&database, RUN_ID).unwrap();
    rival.begin(PLAN).unwrap();
    store.begin(BUILD).unwrap();
    assert_eq!(store.row_status(PLAN), Some(NativeStageStatus::Running));
    assert_eq!(store.row_status(BUILD), Some(NativeStageStatus::Running));
    let reopened = RunStore::open(&database, RUN_ID).unwrap();
    assert_eq!(reopened.row_status(PLAN), Some(NativeStageStatus::Running));
}

const CUSTOM_PRICING_VERSION: &str = "custom-2026-02-02";

#[test]
fn the_run_cost_is_stamped_with_the_price_table_loaded_before_the_transaction() {
    let root = aidp_testkit::temp_workspace::bound_tempdir();
    let (store, database) = store(root.path());
    let prices = PriceTable::from_json(&format!(
        "{{\"pricing_version\":\"{CUSTOM_PRICING_VERSION}\",\"tiers\":{{}}}}"
    ));
    assert_eq!(prices.pricing_version(), CUSTOM_PRICING_VERSION);
    store.finish_cost_with(&prices).unwrap();
    let cost = cli_loads_the_run(&database).cost.unwrap();
    assert_eq!(
        cost.pricing_version.as_deref(),
        Some(CUSTOM_PRICING_VERSION)
    );
}

#[test]
fn creating_a_second_store_for_the_same_run_id_is_refused() {
    let root = aidp_testkit::temp_workspace::bound_tempdir();
    let (store, database) = store(root.path());
    store.begin(PLAN).unwrap();
    let mut again = cli_loads_the_run(&database);
    again.feature = Some("LOC-99".into());
    let workspace = again.workspace_root.clone();
    let refusal = RunStore::create_in(
        database.clone(),
        again,
        &StartNativeRun::default(),
        workspace,
    )
    .err()
    .unwrap();
    assert!(matches!(
        refusal.downcast_ref::<RunError>(),
        Some(RunError::Conflict(_))
    ));
    assert_eq!(cli_loads_the_run(&database).feature, None);
    assert_eq!(store.row_status(PLAN), Some(NativeStageStatus::Running));
}

const SELECT_JOURNAL: &str =
    "SELECT kind, entity, seq, event, to_state FROM transitions ORDER BY kind, entity, seq";
const SELECT_RUN_NUM: &str = "SELECT num FROM runs WHERE run_id = ?1";
const SELECT_STATUS_COLUMN: &str = "SELECT status, is_final FROM runs WHERE run_id = ?1";

fn journal(database: &StateDb) -> Vec<(i64, i64, i64, i64, i64)> {
    database
        .read(|connection| {
            let mut select = connection.prepare(SELECT_JOURNAL)?;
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
        .unwrap()
}

fn run_num(database: &StateDb) -> i64 {
    database
        .read(|connection| Ok(connection.query_row(SELECT_RUN_NUM, [RUN_ID], |row| row.get(0))?))
        .unwrap()
}

#[test]
fn every_run_and_stage_move_appends_one_journal_row_with_the_stable_codes() {
    let root = aidp_testkit::temp_workspace::bound_tempdir();
    let (store, database) = store(root.path());
    let num = run_num(&database);
    let stage_entity = |row: i64| num * STAGE_JOURNAL_STRIDE + row;
    store.transition(RunMachineEvent::Started, None).unwrap();
    store.begin(BUILD).unwrap();
    store.fail(BUILD, "boom").unwrap();
    store
        .transition(RunMachineEvent::Halted, Some("boom".into()))
        .unwrap();
    store.reset(&[BUILD.to_string()]).unwrap();
    store.transition(RunMachineEvent::Resumed, None).unwrap();
    assert_eq!(
        journal(&database),
        [
            (TRANSITION_KIND_RUN, num, 1, 1, 2),
            (TRANSITION_KIND_RUN, num, 2, 5, 4),
            (TRANSITION_KIND_RUN, num, 3, 2, 2),
            (TRANSITION_KIND_STAGE, stage_entity(1), 1, 1, 2),
            (TRANSITION_KIND_STAGE, stage_entity(1), 2, 3, 4),
            (TRANSITION_KIND_STAGE, stage_entity(1), 3, 7, 1),
        ]
    );
}

#[test]
fn a_refused_move_changes_nothing_and_journals_nothing() {
    let root = aidp_testkit::temp_workspace::bound_tempdir();
    let (store, database) = store(root.path());
    store.transition(RunMachineEvent::Cancelled, None).unwrap();
    let before = (
        journal(&database),
        cli_loads_the_run(&database).stages.len(),
    );
    let revision = run::find(&database, RUN_ID).unwrap().unwrap().revision;
    let refusal = store
        .transition(RunMachineEvent::Started, None)
        .unwrap_err();
    assert!(refusal.to_string().contains("native_run_terminal"));
    assert!(store.begin(PLAN).is_ok());
    store.settle(PLAN, &accepted_reply(), None, 1).unwrap();
    let again = store.settle(PLAN, &accepted_reply(), None, 1).unwrap_err();
    assert!(again.to_string().contains("native_stage_event_illegal"));
    assert!(matches!(
        again.downcast_ref::<aidp_core::domain_error::DomainError>(),
        Some(aidp_core::domain_error::DomainError::Conflict(_))
    ));
    assert_eq!(store.status(), RunStatus::Cancelled);
    assert_eq!(store.row_status(PLAN), Some(NativeStageStatus::Done));
    assert_eq!(
        run::find(&database, RUN_ID).unwrap().unwrap().revision,
        revision + 2
    );
    assert_eq!(journal(&database).len(), before.0.len() + 2);
}

#[test]
fn a_move_that_changes_no_state_is_not_journaled() {
    let root = aidp_testkit::temp_workspace::bound_tempdir();
    let (store, database) = store(root.path());
    store.transition(RunMachineEvent::Started, None).unwrap();
    store.reset(&[BUILD.to_string()]).unwrap();
    store.reset(&[BUILD.to_string()]).unwrap();
    store.transition(RunMachineEvent::Started, None).unwrap();
    assert_eq!(journal(&database).len(), 1);
}

#[test]
fn approving_the_stale_gate_of_a_paused_run_resumes_it_in_one_update() {
    let root = aidp_testkit::temp_workspace::bound_tempdir();
    let (store, _) = store(root.path());
    store.transition(RunMachineEvent::Started, None).unwrap();
    store.wait_for_gate(PLAN).unwrap();
    store
        .transition(RunMachineEvent::Halted, Some("plan: boom".into()))
        .unwrap();
    assert_eq!(store.view().pending_gate.as_deref(), Some(PLAN));
    store.approve_and_resume(PLAN).unwrap();
    let view = store.view();
    assert_eq!(view.status, RunStatus::Running);
    assert_eq!(view.pending_gate, None);
    assert!(store.is_gate_approved(PLAN));
}

#[test]
fn a_cancelled_run_drops_its_pending_gate_and_refuses_the_approval() {
    let root = aidp_testkit::temp_workspace::bound_tempdir();
    let (store, _) = store(root.path());
    store.transition(RunMachineEvent::Started, None).unwrap();
    store.wait_for_gate(PLAN).unwrap();
    store.transition(RunMachineEvent::Cancelled, None).unwrap();
    assert!(store.approve_and_resume(PLAN).is_err());
    assert!(!store.is_gate_approved(PLAN));
    assert_eq!(store.view().pending_gate, None);
}

#[test]
fn a_refused_resume_leaves_every_row_as_it_was() {
    let root = aidp_testkit::temp_workspace::bound_tempdir();
    let (store, _) = store(root.path());
    store.transition(RunMachineEvent::Started, None).unwrap();
    store.begin(BUILD).unwrap();
    store.fail(BUILD, "boom").unwrap();
    assert!(store.reset_and_resume(&[BUILD.to_string()]).is_err());
    assert!(store
        .skip_and_resume(&[BUILD.to_string()], "by a human")
        .is_err());
    assert_eq!(store.row_status(BUILD), Some(NativeStageStatus::Failed));
}

#[test]
fn a_late_outcome_of_a_row_reset_or_skipped_meanwhile_is_dropped_but_its_usage_counts() {
    let root = aidp_testkit::temp_workspace::bound_tempdir();
    let (store, _) = store(root.path());
    store.transition(RunMachineEvent::Started, None).unwrap();
    store.begin(BUILD).unwrap();
    store.begin(PLAN).unwrap();
    store.reset(&[BUILD.to_string()]).unwrap();
    store.skip(PLAN, "by a human").unwrap();
    let usage = StageUsage {
        cost_usd: Some(0.5),
        ..StageUsage::default()
    };
    store
        .settle(BUILD, &accepted_reply(), Some(&usage), 1)
        .unwrap();
    store
        .settle(PLAN, &accepted_reply(), Some(&usage), 1)
        .unwrap();
    store.cancel_row(BUILD, "late").unwrap();
    store.fail(PLAN, "late").unwrap();
    assert_eq!(store.row_status(BUILD), Some(NativeStageStatus::Pending));
    assert_eq!(store.row_status(PLAN), Some(NativeStageStatus::Skipped));
    assert_eq!(store.row(PLAN).unwrap().cost_usd, Some(0.5));
}

#[test]
fn the_status_column_keeps_the_wire_vocabulary_beside_the_integer_journal() {
    let root = aidp_testkit::temp_workspace::bound_tempdir();
    let (store, database) = store(root.path());
    store.transition(RunMachineEvent::Started, None).unwrap();
    store.wait_for_gate(PLAN).unwrap();
    let read = || -> (String, bool) {
        database
            .read(|connection| {
                Ok(connection.query_row(SELECT_STATUS_COLUMN, [RUN_ID], |row| {
                    Ok((row.get(0)?, row.get(1)?))
                })?)
            })
            .unwrap()
    };
    assert_eq!(read(), ("waiting_gate".to_string(), false));
    store.transition(RunMachineEvent::Failed, None).unwrap();
    assert_eq!(read(), ("failed".to_string(), true));
}

fn accepted_reply() -> NativeReplyEnvelope {
    NativeReplyEnvelope {
        status: "ok".into(),
        summary: "done".into(),
        outputs: Default::default(),
        signals: None,
        follow_ups: Vec::new(),
        assumptions: Vec::new(),
        ask_user_questions: Vec::new(),
    }
}

const MANY_STAGES: usize = 12;
const COUNT_TABLE: &str = "CREATE TEMP TABLE row_writes (what TEXT NOT NULL)";
const COUNT_ROWS: &str = "CREATE TEMP TRIGGER count_stage_rows AFTER INSERT ON main.run_stages BEGIN INSERT INTO row_writes VALUES ('stage'); END; CREATE TEMP TRIGGER count_stage_updates AFTER UPDATE ON main.run_stages BEGIN INSERT INTO row_writes VALUES ('stage'); END; CREATE TEMP TRIGGER count_stage_deletes AFTER DELETE ON main.run_stages BEGIN INSERT INTO row_writes VALUES ('stage'); END; CREATE TEMP TRIGGER count_run_rows AFTER UPDATE ON main.runs BEGIN INSERT INTO row_writes VALUES ('run'); END";
const SELECT_ROW_WRITES: &str = "SELECT COUNT(*) FROM row_writes WHERE what = ?1";
const RUN_ROW: &str = "run";
const STAGE_ROW: &str = "stage";

fn row_writes(database: &StateDb, what: &str) -> i64 {
    database
        .read_writer(|connection| {
            Ok(connection.query_row(SELECT_ROW_WRITES, [what], |row| row.get(0))?)
        })
        .unwrap()
}

fn many_stage_store(root: &std::path::Path) -> (RunStore, Arc<StateDb>, Vec<String>) {
    let names: Vec<String> = (0..MANY_STAGES)
        .map(|index| format!("stage{index}"))
        .collect();
    let state = RunState {
        run_id: RUN_ID.into(),
        pipeline_id: "p".into(),
        workspace_root: root.join("workspace"),
        run_dir: root.join("run"),
        started_at: "2026-01-01T00:00:00Z".into(),
        stages: names
            .iter()
            .map(|name| StageState {
                name: name.clone(),
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    };
    std::fs::create_dir_all(&state.workspace_root).unwrap();
    let database = run::database_for(None, &state.workspace_root).unwrap();
    let workspace = state.workspace_root.clone();
    let store = RunStore::create_in(
        database.clone(),
        state,
        &StartNativeRun::default(),
        workspace,
    )
    .unwrap();
    (store, database, names)
}

#[test]
fn a_multi_stage_run_rewrites_only_what_changed() {
    let root = aidp_testkit::temp_workspace::bound_tempdir();
    let (store, database, names) = many_stage_store(root.path());
    database
        .write(|transaction| {
            transaction.execute_batch(COUNT_TABLE)?;
            transaction.execute_batch(COUNT_ROWS)?;
            Ok(())
        })
        .unwrap();
    let transactions_before = database.io_counts().1;
    for name in &names {
        store.begin(name).unwrap();
        store.settle(name, &accepted_reply(), None, 1).unwrap();
        store.reset(&[]).unwrap();
        store.set_loop_iteration("loop", 1, &[]).unwrap();
    }
    assert_eq!(
        database.io_counts().1 - transactions_before,
        4 * MANY_STAGES as u64
    );
    assert_eq!(row_writes(&database, RUN_ROW), 2 * MANY_STAGES as i64 + 1);
    assert_eq!(row_writes(&database, STAGE_ROW), 2 * MANY_STAGES as i64);
}

#[test]
fn usage_merged_after_an_unknown_model_takes_the_known_one() {
    let known = StageUsage {
        model: Some("opus".to_string()),
        pricing_version: Some("v1".to_string()),
        ..StageUsage::default()
    };
    let merged = merge_usage(Some(StageUsage::default()), &known);
    assert_eq!(merged.model.as_deref(), Some("opus"));
    assert_eq!(merged.pricing_version.as_deref(), Some("v1"));
}

#[test]
fn restarting_stages_asks_their_gates_again_and_counts_their_loops_from_zero() {
    let root = aidp_testkit::temp_workspace::bound_tempdir();
    let (store, _) = store(root.path());
    store.transition(RunMachineEvent::Started, None).unwrap();
    store.approve_gate(PLAN).unwrap();
    store.approve_gate(BUILD).unwrap();
    store.set_loop_iteration(BUILD, 3, &[]).unwrap();
    store
        .transition(RunMachineEvent::Halted, Some("build: boom".into()))
        .unwrap();

    store.restart_and_resume(&[], &[BUILD.to_string()]).unwrap();

    assert!(store.is_gate_approved(PLAN));
    assert!(!store.is_gate_approved(BUILD));
    assert_eq!(store.loop_iteration(BUILD), 0);
}

#[test]
fn an_unpriced_session_leaves_the_cost_unknown() {
    let root = aidp_testkit::temp_workspace::bound_tempdir();
    let (store, _) = store(root.path());
    store.begin(BUILD).unwrap();

    store.add_usage(BUILD, &StageUsage::default()).unwrap();
    store.add_usage(BUILD, &StageUsage::default()).unwrap();

    assert_eq!(store.row(BUILD).unwrap().cost_usd, None);
    let summed =
        super::super::dispatch::add_usage(Some(StageUsage::default()), Some(StageUsage::default()));
    assert_eq!(summed.unwrap().cost_usd, None);
}

/// A session that only adds usage (failed, plan task, shard) counts in the stage tokens too.
#[test]
fn added_usage_counts_in_the_stage_tokens() {
    let root = aidp_testkit::temp_workspace::bound_tempdir();
    let (store, _) = store(root.path());
    store.begin(BUILD).unwrap();
    let used = StageUsage {
        output: 5,
        ..StageUsage::default()
    };

    store.add_usage(BUILD, &used).unwrap();
    store.add_usage(BUILD, &used).unwrap();

    let state = store.state();
    let stage = state.stages.iter().find(|stage| stage.name == BUILD);
    assert_eq!(stage.and_then(|stage| stage.tokens_used), Some(10));
}
