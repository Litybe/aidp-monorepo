//! Integration tests for model update inbox entry, detail and decide routes.

use aidp_core::host_runner::install;
use aidp_core::process_runner::{
    ProcessRunner, ProcessSpec, ScriptedOutput, ScriptedProcessRunner, SpawnedChild,
};
use aidp_gateway::http::{serve_on, HttpConfig};
use aidp_gateway::models::constants::flow_execution::GATEWAY_DIR_ENV;
use aidp_gateway::models::constants::hermes_home::HERMES_DIR;
use aidp_gateway::models::constants::model_update::{
    PROPOSAL_FILE_NAME, SCRIPTS_DIR, SCRIPT_FILE_NAME,
};
use aidp_gateway::models::enums::model_update_status::ModelUpdateStatus;
use aidp_gateway::models::model_update_proposal::ModelUpdateProposal;
use aidp_testkit::{EnvGuard, TempWorkspace};
use serde_json::{json, Value};
use std::fs;
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

const HTTP_ACCEPTED: u16 = 202;
const HTTP_BAD_REQUEST: u16 = 400;
const HTTP_CONFLICT: u16 = 409;
const HTTP_INTERNAL_ERROR: u16 = 500;
const HTTP_NOT_FOUND: u16 = 404;
const HTTP_OK: u16 = 200;
const PROPOSAL_FIXTURE: &str = include_str!("fixtures/model_update/proposal.json");

fn sample_proposal() -> ModelUpdateProposal {
    serde_json::from_str(PROPOSAL_FIXTURE).unwrap()
}

/// The update script, played in memory: records its arguments and settles the proposal.
struct FakeScript {
    log: PathBuf,
}

impl ProcessRunner for FakeScript {
    fn output(&self, spec: &ProcessSpec) -> std::io::Result<std::process::Output> {
        let arguments = &spec.args[1..];
        fs::write(&self.log, arguments.join(" "))?;
        let proposal = PathBuf::from(&spec.envs[GATEWAY_DIR_ENV]).join(PROPOSAL_FILE_NAME);
        let mut data: Value = serde_json::from_slice(&fs::read(&proposal)?)?;
        let ignored = arguments.iter().any(|argument| argument == "ignore");
        data["status"] = json!(if ignored { "ignored" } else { "applied" });
        data["message"] = json!("ok");
        let settled = proposal.with_extension("settled");
        fs::write(&settled, data.to_string())?;
        fs::rename(&settled, &proposal)?;
        ScriptedProcessRunner::new()
            .with_output(ScriptedOutput {
                status_code: 0,
                stdout: Vec::new(),
                stderr: Vec::new(),
            })
            .output(spec)
    }

    fn spawn(&self, spec: &ProcessSpec) -> std::io::Result<Box<dyn SpawnedChild>> {
        Err(std::io::Error::other(spec.program.clone()))
    }
}

fn write_script_file(local_dir: &std::path::Path) {
    let scripts_dir = local_dir.join(HERMES_DIR).join(SCRIPTS_DIR);
    fs::create_dir_all(&scripts_dir).unwrap();
    fs::write(scripts_dir.join(SCRIPT_FILE_NAME), "").unwrap();
}

fn spawn_server(
    state: &TempWorkspace,
    read_only: bool,
) -> (String, aidp_gateway::http::ServeHandle) {
    fs::write(state.path().join(".defaults-seeded"), "").unwrap();
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let handle = serve_on(
        listener,
        HttpConfig {
            state_dir: state.path().to_path_buf(),
            vault_root: Default::default(),
            hook_token: "hook-secret".to_string(),
            ui_token: "ui-secret".to_string(),
            read_only,
            allowed_origins: vec![],
        },
    )
    .unwrap();
    (format!("http://127.0.0.1:{port}/api"), handle)
}

fn wait_for_status(url: &str, expected: &str) -> Value {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let value: Value = ureq::get(url).call().unwrap().into_json().unwrap();
        if value["status"].as_str() == Some(expected) {
            return value;
        }
        if Instant::now() >= deadline {
            panic!("timed out waiting for status {expected}, last={value}");
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn model_update_inbox_detail_decide_and_validation() {
    let home = TempWorkspace::new("model-update-home");
    let state = TempWorkspace::new("model-update-state");
    let local = home.child("local");
    let log = home.child("args.log");
    write_script_file(&local);
    let _runner = install(Arc::new(FakeScript { log: log.clone() }));
    let local_text = local.to_string_lossy().to_string();
    let home_text = home.path().to_string_lossy().to_string();
    let _env = EnvGuard::with(&[
        (
            aidp_gateway::models::constants::hermes_home::HERMES_HOME_ENV,
            None,
        ),
        (
            aidp_gateway::models::constants::hermes_home::LOCAL_APP_DATA_ENV,
            Some(local_text.as_str()),
        ),
        (
            aidp_gateway::models::constants::hermes_home::USER_PROFILE_ENV,
            Some(home_text.as_str()),
        ),
        (
            aidp_gateway::models::constants::hermes_home::HOME_ENV,
            Some(home_text.as_str()),
        ),
    ]);
    let (base, handle) = spawn_server(&state, false);
    match ureq::get(&format!("{base}/inbox/model-update")).call() {
        Err(ureq::Error::Status(code, _)) => assert_eq!(code, HTTP_NOT_FOUND),
        other => panic!("expected 404 without proposal, got {other:?}"),
    }
    let prop_path = state.path().join(PROPOSAL_FILE_NAME);
    fs::write(
        &prop_path,
        serde_json::to_vec_pretty(&sample_proposal()).unwrap(),
    )
    .unwrap();
    let inbox: Value = ureq::get(&format!("{base}/inbox"))
        .call()
        .unwrap()
        .into_json()
        .unwrap();
    assert!(inbox
        .as_array()
        .unwrap()
        .iter()
        .any(|entry| entry["kind"] == "modelUpdate" && entry["fingerprint"] == "prop-1"));
    let detail: Value = ureq::get(&format!("{base}/inbox/model-update"))
        .call()
        .unwrap()
        .into_json()
        .unwrap();
    assert_eq!(detail["id"], "prop-1");
    assert_eq!(detail["status"], "pending");
    match ureq::post(&format!("{base}/inbox/model-update/decide"))
        .send_json(json!({ "decision": "apply", "map": { "bad": "gemini-4-hydrogen" } }))
    {
        Err(ureq::Error::Status(code, _)) => assert_eq!(code, HTTP_BAD_REQUEST),
        other => panic!("expected 400 for invalid map, got {other:?}"),
    }
    let reply = ureq::post(&format!("{base}/inbox/model-update/decide"))
        .send_json(
            json!({ "decision": "apply", "map": { "gemini-4-neon-medium": "gemini-4-hydrogen" } }),
        )
        .unwrap();
    assert_eq!(reply.status(), HTTP_ACCEPTED);
    let final_state = wait_for_status(&format!("{base}/inbox/model-update"), "applied");
    assert_eq!(final_state["status"], "applied");
    assert_eq!(
        fs::read_to_string(&log).unwrap().trim(),
        "apply --map gemini-4-neon-medium=gemini-4-hydrogen"
    );
    let inbox_after: Value = ureq::get(&format!("{base}/inbox"))
        .call()
        .unwrap()
        .into_json()
        .unwrap();
    assert!(!inbox_after
        .as_array()
        .unwrap()
        .iter()
        .any(|entry| entry["kind"] == "modelUpdate"));
    match ureq::post(&format!("{base}/inbox/model-update/decide"))
        .send_json(json!({ "decision": "ignore" }))
    {
        Err(ureq::Error::Status(code, _)) => assert_eq!(code, HTTP_CONFLICT),
        other => panic!("expected 409 for already decided, got {other:?}"),
    }
    handle.stop();
}

#[test]
fn model_update_decide_refuses_in_read_only_mode() {
    let state = TempWorkspace::new("model-update-ro");
    fs::write(
        state.path().join(PROPOSAL_FILE_NAME),
        serde_json::to_vec_pretty(&sample_proposal()).unwrap(),
    )
    .unwrap();
    let (base, handle) = spawn_server(&state, true);
    let resp = ureq::post(&format!("{base}/inbox/model-update/decide"))
        .send_json(json!({ "decision": "ignore" }));
    assert!(matches!(resp, Err(ureq::Error::Status(403, _))));
    assert_eq!(
        ureq::get(&format!("{base}/inbox/model-update"))
            .call()
            .unwrap()
            .status(),
        HTTP_OK
    );
    handle.stop();
}

#[test]
fn model_update_interrupted_by_a_restart_becomes_failed() {
    let state = TempWorkspace::new("model-update-restart");
    let mut proposal = sample_proposal();
    proposal.status = ModelUpdateStatus::Applying;
    fs::write(
        state.path().join(PROPOSAL_FILE_NAME),
        serde_json::to_vec_pretty(&proposal).unwrap(),
    )
    .unwrap();
    let (base, handle) = spawn_server(&state, false);
    let detail = wait_for_status(&format!("{base}/inbox/model-update"), "failed");
    assert!(detail["message"].is_string());
    handle.stop();
}

#[test]
fn model_update_corrupt_file_keeps_inbox_and_returns_500_on_routes() {
    let state = TempWorkspace::new("model-update-corrupt");
    fs::write(state.path().join(PROPOSAL_FILE_NAME), "{broken").unwrap();
    let (base, handle) = spawn_server(&state, false);
    let inbox: Value = ureq::get(&format!("{base}/inbox"))
        .call()
        .unwrap()
        .into_json()
        .unwrap();
    assert!(!inbox
        .as_array()
        .unwrap()
        .iter()
        .any(|entry| entry["kind"] == "modelUpdate"));
    match ureq::get(&format!("{base}/inbox/model-update")).call() {
        Err(ureq::Error::Status(code, _)) => assert_eq!(code, HTTP_INTERNAL_ERROR),
        other => panic!("expected 500 for corrupt proposal, got {other:?}"),
    }
    match ureq::post(&format!("{base}/inbox/model-update/decide"))
        .send_json(json!({ "decision": "ignore" }))
    {
        Err(ureq::Error::Status(code, _)) => assert_eq!(code, HTTP_INTERNAL_ERROR),
        other => panic!("expected 500 for corrupt proposal decide, got {other:?}"),
    }
    handle.stop();
}
