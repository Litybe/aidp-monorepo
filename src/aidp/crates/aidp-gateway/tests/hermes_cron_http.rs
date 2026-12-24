//! `GET /api/hermes/cron` over an isolated Hermes store, and the session file routes of an unknown session.

use aidp_core::process_runner::{ProcessRunner, ProcessSpec, SpawnedChild};
use aidp_gateway::hermes_cron::install_runner;
use aidp_gateway::http::{serve_on, HttpConfig};
use aidp_testkit::{EnvGuard, TempWorkspace};
use serde_json::{json, Value};
use std::fs;
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

const STORE: &str = r#"{"jobs":[{"id":"abc","name":"watchdog","schedule_display":"every 20m","enabled":true,"state":"scheduled","next_run_at":"2026-12-17T13:00:00+01:00","last_status":"ok"}]}"#;
const HTTP_NOT_FOUND: u16 = 404;

#[test]
fn hermes_cron_lists_the_isolated_store_and_session_file_routes_404_for_an_unknown_session() {
    let home = TempWorkspace::new("hermes-cron-home");
    let state = TempWorkspace::new("hermes-cron-state");
    let local = home.child("local");
    fs::create_dir_all(local.join("hermes").join("cron")).unwrap();
    fs::write(local.join("hermes").join("cron").join("jobs.json"), STORE).unwrap();
    let local_text = local.to_string_lossy().to_string();
    let home_text = home.path().to_string_lossy().to_string();
    let _env = EnvGuard::with(&[
        ("LOCALAPPDATA", Some(local_text.as_str())),
        ("USERPROFILE", Some(home_text.as_str())),
        ("HOME", Some(home_text.as_str())),
    ]);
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
            read_only: false,
            allowed_origins: vec![],
        },
    )
    .unwrap();
    let base = format!("http://127.0.0.1:{port}/api");
    let jobs: Value = ureq::get(&format!("{base}/hermes/cron"))
        .call()
        .unwrap()
        .into_json()
        .unwrap();
    assert_eq!(
        jobs,
        json!([{
            "id": "abc",
            "name": "watchdog",
            "schedule": "every 20m",
            "enabled": true,
            "state": "scheduled",
            "nextRunAt": "2026-12-17T13:00:00+01:00",
            "lastRunAt": null,
            "lastStatus": "ok"
        }])
    );
    for tail in ["elements", "files/text?path=/x.txt"] {
        match ureq::get(&format!("{base}/sessions/none/{tail}")).call() {
            Err(ureq::Error::Status(code, _)) => assert_eq!(code, HTTP_NOT_FOUND, "{tail}"),
            other => panic!("expected 404 for {tail}, got {other:?}"),
        }
    }
    handle.stop();
}

const PAUSED_STORE: &str = r#"{"jobs":[{"id":"abc","name":"watchdog","schedule_display":"every 20m","enabled":false,"state":"paused"}]}"#;
const HTTP_BAD_REQUEST: u16 = 400;
const HTTP_OK: u16 = 200;

struct FakeCronRunner {
    jobs_path: PathBuf,
    calls: Mutex<Vec<Vec<String>>>,
}

impl ProcessRunner for FakeCronRunner {
    fn output(&self, spec: &ProcessSpec) -> std::io::Result<std::process::Output> {
        self.calls.lock().unwrap().push(spec.args.clone());
        fs::write(&self.jobs_path, PAUSED_STORE)?;
        #[cfg(windows)]
        let status = std::os::windows::process::ExitStatusExt::from_raw(0);
        #[cfg(unix)]
        let status = std::os::unix::process::ExitStatusExt::from_raw(0);
        Ok(std::process::Output {
            status,
            stdout: Vec::new(),
            stderr: Vec::new(),
        })
    }

    fn spawn(&self, _spec: &ProcessSpec) -> std::io::Result<Box<dyn SpawnedChild>> {
        Err(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "fake cron runner does not spawn",
        ))
    }
}

#[test]
fn hermes_cron_put_runs_the_fake_binary_and_rereads_the_job() {
    let home = TempWorkspace::new("hermes-cron-put-home");
    let state = TempWorkspace::new("hermes-cron-put-state");
    let local = home.child("local");
    let cron = local.join("hermes").join("cron");
    fs::create_dir_all(&cron).unwrap();
    let jobs = cron.join("jobs.json");
    fs::write(&jobs, STORE).unwrap();
    let runner = Arc::new(FakeCronRunner {
        jobs_path: jobs,
        calls: Mutex::new(Vec::new()),
    });
    let _guard = install_runner(runner.clone());
    let local_text = local.to_string_lossy().to_string();
    let home_text = home.path().to_string_lossy().to_string();
    let _env = EnvGuard::with(&[
        ("LOCALAPPDATA", Some(local_text.as_str())),
        ("USERPROFILE", Some(home_text.as_str())),
        ("HOME", Some(home_text.as_str())),
    ]);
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
            read_only: false,
            allowed_origins: vec![],
        },
    )
    .unwrap();
    let url = format!("http://127.0.0.1:{port}/api/hermes/cron");
    let reply = ureq::put(&format!("{url}/abc"))
        .send_json(json!({"enabled": false}))
        .unwrap();
    assert_eq!(reply.status(), HTTP_OK);
    let job: Value = reply.into_json().unwrap();
    assert_eq!(job["id"], "abc");
    assert_eq!(job["enabled"], false);
    assert_eq!(job["state"], "paused");
    assert_eq!(
        runner.calls.lock().unwrap().clone(),
        vec![vec![
            "cron".to_string(),
            "pause".to_string(),
            "abc".to_string()
        ]]
    );
    for (id, body, expected) in [
        ("--help", json!({"enabled": true}), HTTP_BAD_REQUEST),
        ("abc", json!({"enabled": "yes"}), HTTP_BAD_REQUEST),
        ("zzz", json!({"enabled": true}), HTTP_NOT_FOUND),
    ] {
        match ureq::put(&format!("{url}/{id}")).send_json(body) {
            Err(ureq::Error::Status(code, _)) => assert_eq!(code, expected, "{id}"),
            other => panic!("expected {expected} for {id}, got {other:?}"),
        }
    }
    handle.stop();
}
