use super::*;
use crate::bridge_file::write_atomic;
use aidp_testkit::fake_git::FakeGit;
use chrono::Duration as ChronoDuration;

const POLL_MILLIS: u64 = 10;
const TIMEOUT_SECONDS: u64 = 5;
const STALE_SECONDS: i64 = 60;
const STATE_BUSY: &str = "busy";
const OK_RESULT: &str = r#"{"ok":true}"#;
const FAILED_RESULT: &str = r#"{"ok":false}"#;
const SELF_STALE_SECONDS: i64 = 100;

fn heartbeat(
    age_seconds: i64,
    state: Option<HeartbeatState>,
    stale_after: Option<i64>,
) -> Heartbeat {
    Heartbeat {
        at: Some(aidp_util::time::iso_millis(
            Utc::now() - ChronoDuration::seconds(age_seconds),
        )),
        state,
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

/// The editor side of the compile bridge: answers every pending request with `result`.
fn compile_responder(project: &Path, result: &'static str) -> impl Fn(Duration) {
    let requests = join_parts(project, &COMPILE_REQUESTS_DIR);
    let results = join_parts(project, &COMPILE_RESULTS_DIR);
    move |_| {
        std::fs::create_dir_all(&results).unwrap();
        for entry in std::fs::read_dir(&requests).unwrap() {
            std::fs::write(results.join(entry.unwrap().file_name()), result).unwrap();
        }
    }
}

fn ready(request: &UnityReadyRequest) -> UnityReadyReport {
    ensure_ready(&FakeGit::new(), request).unwrap()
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
        &heartbeat(10, Some(HeartbeatState::Idle), None),
        now,
        STALE_SECONDS
    ));
    assert!(!heartbeat_is_fresh(
        &heartbeat(90, Some(HeartbeatState::Idle), None),
        now,
        STALE_SECONDS
    ));
    assert!(heartbeat_is_fresh(
        &heartbeat(
            90,
            Some(HeartbeatState::Other(STATE_BUSY.to_string())),
            Some(SELF_STALE_SECONDS)
        ),
        now,
        STALE_SECONDS
    ));
    assert!(!heartbeat_is_fresh(
        &heartbeat(10, None, None),
        now,
        STALE_SECONDS
    ));
    assert!(!heartbeat_is_fresh(
        &heartbeat(1, Some(HeartbeatState::Quitting), None),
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
    write_heartbeat(dir.path(), &heartbeat(1, Some(HeartbeatState::Idle), None));
    let editor = compile_responder(dir.path(), OK_RESULT);
    let report = ensure_ready_pausing(&FakeGit::new(), &request(dir.path()), &editor).unwrap();
    assert!(report.ok);
    assert!(report.blocked.is_none());
    assert!(!report.opened);
}

#[test]
fn a_red_compile_is_blocked_compile_failed() {
    let dir = tempfile::tempdir().unwrap();
    write_heartbeat(dir.path(), &heartbeat(1, Some(HeartbeatState::Idle), None));
    let editor = compile_responder(dir.path(), FAILED_RESULT);
    let report = ensure_ready_pausing(&FakeGit::new(), &request(dir.path()), &editor).unwrap();
    assert!(!report.ok);
    assert_eq!(report.blocked, Some(ReadyBlock::CompileFailed));
}

#[test]
fn a_silent_compile_bridge_is_blocked_compile_failed() {
    let dir = tempfile::tempdir().unwrap();
    write_heartbeat(dir.path(), &heartbeat(1, Some(HeartbeatState::Idle), None));
    let mut silent = request(dir.path());
    silent.timeout_seconds = 0;
    let report = ready(&silent);
    assert_eq!(report.blocked, Some(ReadyBlock::CompileFailed));
}

#[test]
fn a_stale_editor_stays_closed_when_opening_is_disabled() {
    let dir = tempfile::tempdir().unwrap();
    write_heartbeat(
        dir.path(),
        &heartbeat(500, Some(HeartbeatState::Idle), None),
    );
    let report = ready(&request(dir.path()));
    assert_eq!(report.blocked, Some(ReadyBlock::EditorClosed));
    assert!(!report.opened);
}

#[test]
fn an_editor_that_cannot_be_started_is_blocked_open_failed() {
    let dir = tempfile::tempdir().unwrap();
    let mut opening = request(dir.path());
    opening.open_if_closed = true;
    let git = FakeGit::new();
    let report = ensure_ready(&git, &opening).unwrap();
    assert_eq!(report.blocked, Some(ReadyBlock::EditorOpenFailed));
    let refused = git.unsupported();
    assert!(refused[0].contains(FLAG_PROJECT_PATH), "{refused:?}");
}

#[test]
fn a_branch_is_ignored_when_the_project_is_not_a_git_checkout() {
    let dir = tempfile::tempdir().unwrap();
    let mut branched = request(dir.path());
    branched.branch = Some("feat/x".to_string());
    let report = ready(&branched);
    assert!(report.branch.is_none());
    assert_eq!(report.blocked, Some(ReadyBlock::EditorClosed));
}

#[test]
fn an_editor_silent_for_135_seconds_is_not_closed_by_default() {
    let dir = tempfile::tempdir().unwrap();
    write_heartbeat(
        dir.path(),
        &heartbeat(135, Some(HeartbeatState::Idle), None),
    );
    let editor = compile_responder(dir.path(), OK_RESULT);
    let mut request = request(dir.path());
    request.stale_seconds = UnityReadyRequest::new(dir.path().to_path_buf()).stale_seconds;
    let report = ensure_ready_pausing(&FakeGit::new(), &request, &editor).unwrap();
    assert!(report.ok, "{:?}", report.blocked);
}

#[test]
fn only_the_line_ending_change_is_discarded_before_a_checkout() {
    let dir = tempfile::tempdir().unwrap();
    let git = FakeGit::new();
    git.seed(
        dir.path(),
        None,
        "main",
        &[("eol.txt", "a\nb\n"), ("real.txt", "a")],
    );
    std::fs::write(dir.path().join("eol.txt"), "a\r\nb\r\n").unwrap();
    std::fs::write(dir.path().join("real.txt"), "changed").unwrap();
    discard_editor_noise(&git, dir.path()).unwrap();
    let read = |name: &str| std::fs::read_to_string(dir.path().join(name)).unwrap();
    assert_eq!(read("eol.txt"), "a\nb\n");
    assert_eq!(read("real.txt"), "changed");
}
