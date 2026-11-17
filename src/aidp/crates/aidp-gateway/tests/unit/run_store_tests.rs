use super::*;
use aidp_core::models::run_state::GateDecision;
use aidp_core::run::{GateDecisionKind, StageState};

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
    let root = aidp_testkit::bound_tempdir();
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
    let root = aidp_testkit::bound_tempdir();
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
    let root = aidp_testkit::bound_tempdir();
    let (store, database) = store(root.path());
    assert!(store.state().gates.is_empty());

    let mut from_cli = cli_loads_the_run(&database);
    run::update_state(&mut from_cli, |fresh| {
        fresh.gates.push(gate("review"));
        fresh.workflow_run_id = Some("workflow-1".into());
        Ok(())
    })
    .unwrap();

    store.set_loop_iteration("container", 2).unwrap();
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
    let root = aidp_testkit::bound_tempdir();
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
    let root = aidp_testkit::bound_tempdir();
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
    let root = aidp_testkit::bound_tempdir();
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
        refusal.downcast_ref::<aidp_core::Error>(),
        Some(aidp_core::Error::Conflict(_))
    ));
    assert_eq!(cli_loads_the_run(&database).feature, None);
    assert_eq!(store.row_status(PLAN), Some(NativeStageStatus::Running));
}
