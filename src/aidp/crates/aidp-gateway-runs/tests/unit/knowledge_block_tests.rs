use super::*;
use crate::models::enums::RunMachineEvent;
use aidp_core::models::enums::run_status::RunStatus;
use aidp_gateway_base::models::native_run_start::StartNativeRun;
use std::collections::BTreeMap;

const ENABLED: &str = "version: 5
id: p
settings:
  knowledge: true
stages:
  - name: plan
    agent: planner
  - name: implement
";

const DISABLED: &str = "version: 5
id: p
stages:
  - name: plan
    agent: planner
";

fn state_for(root: &Path, pipeline_text: &str) -> RunState {
    let pipeline_path = root.join("p.yaml");
    std::fs::write(&pipeline_path, pipeline_text).unwrap();
    RunState {
        run_id: "20260101-000000-0000".into(),
        pipeline_path,
        pipeline_id: "p".into(),
        workspace_root: root.join("workspace"),
        run_dir: root.join("run"),
        started_at: "2026-01-01T00:00:00Z".into(),
        ..Default::default()
    }
}

#[test]
fn an_enabled_pipeline_freezes_a_block_per_agent_stage_in_the_given_gateway_only() {
    let root = aidp_testkit::temp_workspace::bound_tempdir();
    let gateway = root.path().join("gateway");
    std::fs::create_dir_all(root.path().join("workspace")).unwrap();
    let mut state = state_for(root.path(), ENABLED);

    freeze(&gateway, None, None, &mut state);

    let names: Vec<&str> = state.stage_knowledge.keys().map(String::as_str).collect();
    assert_eq!(names, ["implement", "plan"]);
    assert!(gateway.join("memory").is_dir());
}

const FROZEN_BLOCK: &str = "already frozen";

fn store_for(root: &Path, pipeline_text: &str, frozen: &[(&str, &str)]) -> RunStore {
    let mut state = state_for(root, pipeline_text);
    std::fs::create_dir_all(&state.run_dir).unwrap();
    std::fs::create_dir_all(&state.workspace_root).unwrap();
    for (stage, block) in frozen {
        state
            .stage_knowledge
            .insert(stage.to_string(), block.to_string());
    }
    let workspace = state.workspace_root.clone();
    RunStore::create(state, &StartNativeRun::default(), workspace).unwrap()
}

#[test]
fn freeze_store_fills_the_stages_the_store_state_reads_and_persists_them() {
    let root = aidp_testkit::temp_workspace::bound_tempdir();
    let store = store_for(root.path(), ENABLED, &[]);

    freeze_store(&root.path().join("gateway"), None, None, &store);

    let names: Vec<String> = store.state().stage_knowledge.keys().cloned().collect();
    assert_eq!(names, ["implement", "plan"]);
    let database = aidp_core::run::database_for(None, &store.state().workspace_root).unwrap();
    let reopened = RunStore::open(&database, &store.run_id()).unwrap();
    assert_eq!(reopened.state().stage_knowledge.len(), 2);
}

#[test]
fn freeze_store_keeps_a_stage_already_frozen() {
    let root = aidp_testkit::temp_workspace::bound_tempdir();
    let store = store_for(root.path(), ENABLED, &[("plan", FROZEN_BLOCK)]);

    freeze_store(&root.path().join("gateway"), None, None, &store);

    let blocks = store.state().stage_knowledge;
    assert_eq!(blocks["plan"], FROZEN_BLOCK);
    assert!(blocks.contains_key("implement"));
}

#[test]
fn merging_blocks_never_overwrites_a_frozen_stage_nor_the_run_status() {
    let root = aidp_testkit::temp_workspace::bound_tempdir();
    let store = store_for(root.path(), ENABLED, &[("plan", FROZEN_BLOCK)]);
    store.transition(RunMachineEvent::Cancelled, None).unwrap();

    store
        .merge_stage_knowledge(BTreeMap::from([
            ("plan".to_string(), "other".to_string()),
            ("implement".to_string(), "new".to_string()),
        ]))
        .unwrap();

    let blocks = store.state().stage_knowledge;
    assert_eq!(blocks["plan"], FROZEN_BLOCK);
    assert_eq!(blocks["implement"], "new");
    assert_eq!(store.status(), RunStatus::Cancelled);
}

#[test]
fn a_pipeline_without_the_setting_freezes_nothing() {
    let root = aidp_testkit::temp_workspace::bound_tempdir();
    let gateway = root.path().join("gateway");
    let mut state = state_for(root.path(), DISABLED);

    freeze(&gateway, None, None, &mut state);

    assert!(state.stage_knowledge.is_empty());
    assert!(!gateway.exists());
}

#[test]
fn an_unreadable_pipeline_is_skipped() {
    let root = aidp_testkit::temp_workspace::bound_tempdir();
    let mut state = state_for(root.path(), ENABLED);
    state.pipeline_path = root.path().join("missing.yaml");

    freeze(&root.path().join("gateway"), None, None, &mut state);

    assert!(state.stage_knowledge.is_empty());
}
