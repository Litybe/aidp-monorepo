use super::{run_vault, seeded_inputs, stages_of, NativeDeps, NativeRunManager, RunStore};
use aidp_core::models::constants::run_inputs::INPUT_PROMPT;
use aidp_core::models::constants::run_inputs::{INPUT_JIRA_KEY, INPUT_TARGET};
use aidp_gateway_base::models::native_run_start::StartNativeRun;
use serde_json::{json, Value};
use std::collections::BTreeMap;

const KEY: &str = "LOC-7";
const OTHER_KEY: &str = "LOC-8";
const PROMPT: &str = "Add a retry button";
const BLANK_PROMPT: &str = "  ";
const INSTANCE_VAULT: &str = "instance-vault";
const REQUEST_VAULT: &str = "request-vault";

#[test]
fn configured_native_vault_is_used_and_empty_host_vault_disables_global_fallback() {
    let workspace = aidp_testkit::temp_workspace::TempWorkspace::new(INSTANCE_VAULT);
    let instance = workspace.child(INSTANCE_VAULT);
    let explicit = workspace.child(REQUEST_VAULT);
    std::fs::create_dir_all(&instance).unwrap();
    std::fs::create_dir_all(&explicit).unwrap();
    let request = StartNativeRun::default();
    assert_eq!(
        run_vault(&request, workspace.path(), Some(&instance))
            .unwrap()
            .root,
        instance
    );
    assert!(run_vault(&request, workspace.path(), Some(std::path::Path::new(""))).is_none());
    let request = StartNativeRun {
        vault: Some(explicit.clone()),
        ..Default::default()
    };
    assert_eq!(
        run_vault(&request, workspace.path(), Some(&instance))
            .unwrap()
            .root,
        explicit
    );
}

fn request(inputs: BTreeMap<String, Value>) -> StartNativeRun {
    StartNativeRun {
        target: Some(KEY.to_string()),
        inputs,
        ..StartNativeRun::default()
    }
}

#[test]
fn a_target_seeds_target_and_jira_key() {
    let inputs = seeded_inputs(&request(BTreeMap::new()));
    assert_eq!(inputs[INPUT_TARGET], json!(KEY));
    assert_eq!(inputs[INPUT_JIRA_KEY], json!(KEY));
}

#[test]
fn a_prompt_driven_run_keeps_the_target_but_gets_no_jira_key() {
    let inputs = seeded_inputs(&request(BTreeMap::from([(
        INPUT_PROMPT.to_string(),
        json!(PROMPT),
    )])));
    assert_eq!(inputs[INPUT_TARGET], json!(KEY));
    assert!(!inputs.contains_key(INPUT_JIRA_KEY));
}

#[test]
fn a_blank_prompt_does_not_make_the_run_prompt_driven() {
    let inputs = seeded_inputs(&request(BTreeMap::from([(
        INPUT_PROMPT.to_string(),
        json!(BLANK_PROMPT),
    )])));
    assert_eq!(inputs[INPUT_JIRA_KEY], json!(KEY));
}

#[test]
fn explicit_inputs_win_over_the_seeds() {
    let inputs = seeded_inputs(&request(BTreeMap::from([
        (INPUT_TARGET.to_string(), json!(OTHER_KEY)),
        (INPUT_JIRA_KEY.to_string(), json!(OTHER_KEY)),
    ])));
    assert_eq!(inputs[INPUT_TARGET], json!(OTHER_KEY));
    assert_eq!(inputs[INPUT_JIRA_KEY], json!(OTHER_KEY));
}

const LOOP_PIPELINE: &str = "version: 5\nid: demo\nstages:\n  - { name: review, agent: reviewer }\n  - name: correction\n    type: loop\n    body:\n      - { name: fix, agent: executor }\n";

#[test]
fn restarting_from_a_layer_reaches_the_stages_inside_its_loops() {
    let pipe: aidp_core::models::pipeline::Pipeline = serde_yaml::from_str(LOOP_PIPELINE).unwrap();
    let layers = vec![vec!["correction".to_string()]];
    assert_eq!(stages_of(&pipe, &layers), ["correction", "fix"]);
}

const ONE_STAGE_PIPELINE: &str =
    "version: 5\nid: demo\nstages:\n  - { name: review, agent: reviewer }\n";

#[test]
fn a_second_load_of_a_run_keeps_the_first_control() {
    let dir = aidp_testkit::temp_workspace::bound_tempdir();
    let state_dir = dir.path().join("state");
    std::fs::create_dir_all(&state_dir).unwrap();
    let pipeline_path = dir.path().join("p.yaml");
    std::fs::write(&pipeline_path, ONE_STAGE_PIPELINE).unwrap();
    let state = aidp_core::models::run_state::RunState {
        run_id: "run-1".to_string(),
        run_dir: dir.path().join("run"),
        workspace_root: dir.path().to_path_buf(),
        pipeline_path,
        ..Default::default()
    };
    let database = aidp_core::run::database_for(None, dir.path()).unwrap();
    let request = StartNativeRun {
        no_vault: true,
        ..StartNativeRun::default()
    };
    let workspace = dir.path().to_path_buf();
    let first = RunStore::create_in(database.clone(), state, &request, workspace).unwrap();
    let second = RunStore::open(&database, "run-1").unwrap();
    let bus = std::sync::Arc::new(aidp_gateway_base::bus::Bus::new());
    let projects = std::sync::Arc::new(aidp_gateway_sessions::projects::Projects::load(&state_dir));
    let sessions = aidp_gateway_sessions::sessions::SessionManager::load_with_runner(
        &state_dir,
        bus.clone(),
        projects.clone(),
        std::sync::Arc::new(aidp_core::process_runner::ScriptedProcessRunner::new()),
    );
    let manager = NativeRunManager::new(NativeDeps::new(
        sessions,
        projects,
        bus,
        std::sync::Arc::new(aidp_gateway_base::models::budget_guard::AlwaysAllow),
        std::sync::Arc::new(aidp_gateway_base::models::local_lock::LocalLock::default()),
        &state_dir,
        None,
    ));

    let kept = manager.register(std::sync::Arc::new(first)).unwrap();
    let again = manager.register(std::sync::Arc::new(second)).unwrap();

    assert!(std::sync::Arc::ptr_eq(&kept, &again));
}
