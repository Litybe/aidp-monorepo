//! `GET /api/hermes/cron` over an isolated Hermes store, and the session file routes of an unknown session.

use aidp_gateway::http::{serve_on, HttpConfig};
use aidp_testkit::{EnvGuard, TempWorkspace};
use serde_json::{json, Value};
use std::fs;
use std::net::TcpListener;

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
