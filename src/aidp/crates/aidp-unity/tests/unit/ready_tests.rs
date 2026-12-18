use super::*;
use chrono::Duration as ChronoDuration;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

const POLL_MILLIS: u64 = 10;
const TIMEOUT_SECONDS: u64 = 5;
const SHORT_TIMEOUT_SECONDS: u64 = 1;
const STALE_SECONDS: i64 = 60;
const STATE_BUSY: &str = "busy";
const OK_RESULT: &str = r#"{"ok":true}"#;
const FAILED_RESULT: &str = r#"{"ok":false}"#;
const SELF_STALE_SECONDS: i64 = 100;

fn heartbeat(age_seconds: i64, state: Option<&str>, stale_after: Option<i64>) -> Heartbeat {
    Heartbeat {
        at: Some((Utc::now() - ChronoDuration::seconds(age_seconds)).to_rfc3339()),
        state: state.map(str::to_string),
        stale_after_seconds: stale_after,
    }
}

fn write_heartbeat(project: &Path, heartbeat: &Heartbeat) {
    let body = serde_json::json!({
        "at": heartbeat.at,
        "state": heartbeat.state,
        "staleAfterSeconds": heartbeat.stale_after_seconds,
    });
    write_atomic(&join_parts(project, &HEARTBEAT_FILE), &body.to_string()).unwrap();
}

fn compile_responder(
    project: PathBuf,
    result: &'static str,
) -> (Arc<AtomicBool>, std::thread::JoinHandle<()>) {
    let stop = Arc::new(AtomicBool::new(false));
    let flag = stop.clone();
    let handle = std::thread::spawn(move || {
        let requests = join_parts(&project, &COMPILE_REQUESTS_DIR);
        let results = join_parts(&project, &COMPILE_RESULTS_DIR);
        while !flag.load(Ordering::SeqCst) {
            if let Ok(entries) = std::fs::read_dir(&requests) {
                for entry in entries.flatten() {
                    let name = entry.file_name();
                    if name.to_string_lossy().ends_with(".json") {
                        let _ = std::fs::create_dir_all(&results);
                        let _ = std::fs::write(results.join(&name), result);
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(POLL_MILLIS));
        }
    });
    (stop, handle)
}

fn request(project: &Path) -> UnityReadyRequest {
    let mut request = UnityReadyRequest::new(project.to_path_buf());
    request.timeout_seconds = TIMEOUT_SECONDS;
    request.poll_millis = POLL_MILLIS;
    request.open_if_closed = false;
    request
}

#[test]
fn heartbeat_freshness_uses_the_larger_of_the_two_limits_and_needs_a_state() {
    let now = Utc::now();
    assert!(heartbeat_is_fresh(
        &heartbeat(10, Some(HEARTBEAT_STATE_IDLE), None),
        now,
        STALE_SECONDS
    ));
    assert!(!heartbeat_is_fresh(
        &heartbeat(90, Some(HEARTBEAT_STATE_IDLE), None),
        now,
        STALE_SECONDS
    ));
    assert!(heartbeat_is_fresh(
        &heartbeat(90, Some(STATE_BUSY), Some(SELF_STALE_SECONDS)),
        now,
        STALE_SECONDS
    ));
    assert!(!heartbeat_is_fresh(
        &heartbeat(10, None, None),
        now,
        STALE_SECONDS
    ));
    assert!(!heartbeat_is_fresh(
        &Heartbeat::default(),
        now,
        STALE_SECONDS
    ));
}

#[test]
fn a_fresh_editor_and_a_green_compile_are_ready() {
    let dir = tempfile::tempdir().unwrap();
    write_heartbeat(dir.path(), &heartbeat(1, Some(HEARTBEAT_STATE_IDLE), None));
    let (stop, handle) = compile_responder(dir.path().to_path_buf(), OK_RESULT);
    let report = ensure_ready(&request(dir.path())).unwrap();
    stop.store(true, Ordering::SeqCst);
    handle.join().unwrap();
    assert!(report.ok);
    assert!(report.blocked.is_none());
    assert!(!report.opened);
}

#[test]
fn a_red_compile_is_blocked_compile_failed() {
    let dir = tempfile::tempdir().unwrap();
    write_heartbeat(dir.path(), &heartbeat(1, Some(HEARTBEAT_STATE_IDLE), None));
    let (stop, handle) = compile_responder(dir.path().to_path_buf(), FAILED_RESULT);
    let report = ensure_ready(&request(dir.path())).unwrap();
    stop.store(true, Ordering::SeqCst);
    handle.join().unwrap();
    assert!(!report.ok);
    assert_eq!(report.blocked.as_deref(), Some(BLOCKED_COMPILE_FAILED));
}

#[test]
fn a_silent_compile_bridge_is_blocked_compile_failed() {
    let dir = tempfile::tempdir().unwrap();
    write_heartbeat(dir.path(), &heartbeat(1, Some(HEARTBEAT_STATE_IDLE), None));
    let mut silent = request(dir.path());
    silent.timeout_seconds = SHORT_TIMEOUT_SECONDS;
    let report = ensure_ready(&silent).unwrap();
    assert_eq!(report.blocked.as_deref(), Some(BLOCKED_COMPILE_FAILED));
}

#[test]
fn a_stale_editor_stays_closed_when_opening_is_disabled() {
    let dir = tempfile::tempdir().unwrap();
    write_heartbeat(
        dir.path(),
        &heartbeat(500, Some(HEARTBEAT_STATE_IDLE), None),
    );
    let report = ensure_ready(&request(dir.path())).unwrap();
    assert_eq!(report.blocked.as_deref(), Some(BLOCKED_EDITOR_CLOSED));
    assert!(!report.opened);
}

#[test]
fn an_editor_that_cannot_be_started_is_blocked_open_failed() {
    let dir = tempfile::tempdir().unwrap();
    let mut opening = request(dir.path());
    opening.open_if_closed = true;
    opening.editor = Some(dir.path().join("no-such-unity-editor"));
    let report = ensure_ready(&opening).unwrap();
    assert_eq!(report.blocked.as_deref(), Some(BLOCKED_EDITOR_OPEN_FAILED));
}

#[test]
fn a_branch_is_ignored_when_the_project_is_not_a_git_checkout() {
    let dir = tempfile::tempdir().unwrap();
    let mut branched = request(dir.path());
    branched.branch = Some("feat/x".to_string());
    let report = ensure_ready(&branched).unwrap();
    assert!(report.branch.is_none());
    assert_eq!(report.blocked.as_deref(), Some(BLOCKED_EDITOR_CLOSED));
}
