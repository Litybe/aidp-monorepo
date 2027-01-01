use crate::common;
use common::*;

const NOT_FOUND_EXIT: i32 = 3;
const USAGE_EXIT: i32 = 7;

#[test]
fn help_lists_the_exec_flags() {
    let ws = workspace();
    let out = aidp(&ws)
        .args(["run", "exec", "--help"])
        .output()
        .expect("help");
    assert!(out.status.success());
    let help = String::from_utf8_lossy(&out.stdout);
    for flag in [
        "--target",
        "--inputs-file",
        "--input",
        "--provider",
        "--approve-gate",
        "--foreground",
    ] {
        assert!(help.contains(flag), "missing {flag} in {help}");
    }
}

#[test]
fn unknown_template_exits_not_found() {
    let ws = workspace();
    let out = aidp_with_fixture_skill(&ws)
        .args([
            "run",
            "exec",
            "no-such-template",
            "--target",
            "X-1",
            "--no-vault",
        ])
        .output()
        .expect("exec");
    assert_eq!(out.status.code(), Some(NOT_FOUND_EXIT));
}

#[test]
fn malformed_input_exits_usage() {
    let ws = workspace();
    let out = aidp_with_fixture_skill(&ws)
        .args([
            "run",
            "exec",
            "dev",
            "--target",
            "X-1",
            "--input",
            "nokeyvalue",
        ])
        .output()
        .expect("exec");
    assert_eq!(out.status.code(), Some(USAGE_EXIT));
}

/// The daemon owns `projects.json`: `run exec` registers the workspace through its API.
#[test]
fn exec_registers_the_workspace_through_the_daemon() {
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let daemon = std::thread::spawn(move || {
        [
            r#"{"id":"P-1","name":"cli-surface","path":"/w"}"#,
            r#"{"runId":"R-1"}"#,
        ]
        .map(|reply| {
            let (mut stream, _) = listener.accept().unwrap();
            let request = aidp_testkit::fake_http::read_request(&mut stream).unwrap();
            let response = aidp_testkit::fake_http::json_response("200 OK", reply);
            aidp_testkit::fake_http::respond_and_close(stream, &response).unwrap();
            request
        })
    });
    let ws = workspace();
    let out = aidp_with_fixture_skill(&ws)
        .args([
            "run",
            "exec",
            "dev",
            "--target",
            "X-1",
            "--no-vault",
            "--url",
        ])
        .arg(&url)
        .output()
        .expect("exec");
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let [registration, start] = daemon.join().unwrap();
    assert!(registration.head.starts_with("POST /api/projects "));
    assert!(start.head.starts_with("POST /api/runs "));
    let body: serde_json::Value = serde_json::from_str(&start.body).unwrap();
    assert_eq!(body["projectId"], "P-1");
    let projects = ws.child("home").join(".aidp/gateway/projects.json");
    assert!(!projects.exists());
}
