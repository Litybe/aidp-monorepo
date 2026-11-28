//! URL extraction and the spawn, run, fail and stop lifecycle against a fake program.

use super::*;
use std::time::{Duration, Instant};

const URL: &str = "https://claude.ai/code/session_abc";
const WAIT: Duration = Duration::from_secs(10);

fn project() -> Project {
    Project {
        id: "p1".into(),
        name: "game".into(),
        path: ".".into(),
        runs_count: 0,
        test_checkout: None,
    }
}

fn manager(script: &'static str) -> RemoteSessions {
    RemoteSessions::new(Box::new(move |_, _| {
        let mut command = Command::new("sh");
        command.args(["-c", script]);
        Ok(command)
    }))
}

fn wait_for(manager: &RemoteSessions, done: impl Fn(&RemoteSession) -> bool) -> RemoteSession {
    let deadline = Instant::now() + WAIT;
    loop {
        if let Some(session) = manager.list().into_iter().find(&done) {
            return session;
        }
        assert!(Instant::now() < deadline, "condition not reached");
        thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn extracts_the_claude_url_from_a_line() {
    assert_eq!(
        extract_url(&format!("Open {URL} now")),
        Some(URL.to_string())
    );
    assert_eq!(
        extract_url(&format!("\u{1b}[1m{URL}\u{1b}[0m")),
        Some(URL.to_string())
    );
    assert_eq!(
        extract_url("see https://example.com then https://claude.ai/code/x"),
        Some("https://claude.ai/code/x".to_string())
    );
}

#[test]
fn ignores_lines_without_a_claude_url() {
    assert_eq!(extract_url("https://example.com/a"), None);
    assert_eq!(extract_url("claude.ai without scheme"), None);
}

#[test]
fn url_flips_starting_to_running_then_stop_removes_it() {
    let manager = manager("echo https://claude.ai/code/session_abc; sleep 30");
    let created = manager.start(&project(), None);
    assert_eq!(created.name, "game");
    let running = wait_for(&manager, |s| s.status == RemoteSessionStatus::Running);
    assert_eq!(running.url.as_deref(), Some(URL));
    assert!(manager.stop(&created.id));
    assert!(manager.list().is_empty());
    assert!(!manager.stop(&created.id));
}

#[test]
fn clean_exit_is_exited_and_nonzero_is_failed_with_output() {
    let exited = manager("echo hi");
    exited.start(&project(), Some("custom"));
    let done = wait_for(&exited, |s| s.status == RemoteSessionStatus::Exited);
    assert_eq!(done.name, "custom");
    assert!(done.ended_at.is_some());

    let failed = manager("echo boom >&2; exit 3");
    failed.start(&project(), None);
    let done = wait_for(&failed, |s| s.status == RemoteSessionStatus::Failed);
    assert_eq!(done.error.as_deref(), Some("boom"));
}

#[test]
fn spawn_error_is_a_failed_session() {
    let manager = RemoteSessions::new(Box::new(|_, _| Ok(Command::new("/nonexistent/claude"))));
    let session = manager.start(&project(), None);
    assert_eq!(session.status, RemoteSessionStatus::Failed);
    assert!(session
        .error
        .expect("error")
        .starts_with(SPAWN_ERROR_PREFIX));
    assert_eq!(manager.list().len(), 1);
}

#[test]
fn list_is_newest_first() {
    let manager = manager("sleep 30");
    let first = manager.start(&project(), None);
    let second = manager.start(&project(), None);
    let ids: Vec<String> = manager.list().into_iter().map(|s| s.id).collect();
    assert_eq!(ids, vec![second.id, first.id]);
    manager.stop_all();
}

#[test]
fn it_production_spawns_claude_remote_control_with_the_name() {
    let workspace = aidp_testkit::TempWorkspace::new("remote-production");
    let shim = aidp_testkit::ProcShim::new("claude", &workspace);
    shim.set_stdout(&format!("{URL}\n"));
    let _env = aidp_testkit::EnvGuard::unset("AIDP_CLAUDE_BIN");
    let manager = RemoteSessions::production();
    manager.start(&project(), Some("named"));
    let done = wait_for(&manager, |s| s.status == RemoteSessionStatus::Exited);
    assert_eq!(done.url.as_deref(), Some(URL));
    assert_eq!(done.name, "named");
    assert_eq!(shim.argv(), ["remote-control", "--name", "named"]);
}
