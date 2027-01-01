use super::*;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

const POLL: Duration = Duration::from_millis(10);
const TIMEOUT_SECONDS: u64 = 10;
const SHORT_TIMEOUT_SECONDS: u64 = 1;
const FAILING_TEST: &str = "Game.Tests.Fails";
const FLAKY_TEST: &str = "Game.Tests.Flaky";
const KNOWN_TEST: &str = "Game.Tests.Known";
const FULL_RESULT: &str = r#"{"total":10,"passed":6,"failed":3,"skipped":1,"failures":[{"name":"Game.Tests.Fails"},{"name":"Game.Tests.Flaky"},{"name":"Game.Tests.Known"}]}"#;
const ONLY_FAILS_RESULT: &str =
    r#"{"total":2,"passed":1,"failed":1,"failures":[{"name":"Game.Tests.Fails"}]}"#;
const ERROR_RESULT: &str = r#"{"error":"compile error"}"#;
const FILTER_KEY: &str = "filter";

fn responder(
    project: PathBuf,
    answer: impl Fn(&serde_json::Value) -> String + Send + 'static,
) -> (
    Arc<AtomicBool>,
    std::thread::JoinHandle<Vec<serde_json::Value>>,
) {
    let stop = Arc::new(AtomicBool::new(false));
    let flag = stop.clone();
    let handle = std::thread::spawn(move || {
        let results = join_parts(&project, &TEST_RESULTS_DIR);
        let requests = results.join(TEST_REQUESTS_DIR);
        let mut seen = Vec::new();
        let mut handled = HashSet::new();
        while !flag.load(Ordering::SeqCst) {
            if let Ok(entries) = std::fs::read_dir(&requests) {
                for entry in entries.flatten() {
                    let name = entry.file_name();
                    let body = std::fs::read_to_string(entry.path()).unwrap_or_default();
                    let Some(value) = serde_json::from_str::<serde_json::Value>(&body).ok() else {
                        continue;
                    };
                    if name.to_string_lossy().ends_with(".tmp") || !handled.insert(name.clone()) {
                        continue;
                    }
                    std::fs::write(results.join(&name), answer(&value)).unwrap();
                    seen.push(value);
                }
            }
            std::thread::sleep(POLL);
        }
        seen
    });
    (stop, handle)
}

fn request(project: &Path) -> TestRunRequest {
    let mut request = TestRunRequest::new(
        crate::models::enums::TestMode::Editor,
        TestPlatform::EditMode,
        project.to_path_buf(),
        project.join("out"),
    );
    request.timeout_seconds = TIMEOUT_SECONDS;
    request.poll_millis = POLL.as_millis() as u64;
    request
}

#[test]
fn round_trip_returns_the_bridge_result_for_a_whole_suite() {
    let dir = tempfile::tempdir().unwrap();
    let (stop, handle) = responder(dir.path().to_path_buf(), |_| FULL_RESULT.to_string());
    let result = request_run(
        dir.path(),
        TestPlatform::EditMode,
        &[],
        TIMEOUT_SECONDS,
        POLL,
    )
    .unwrap();
    stop.store(true, Ordering::SeqCst);
    let seen = handle.join().unwrap();
    assert_eq!(result.total, 10);
    assert_eq!(result.failures.len(), 3);
    assert!(seen[0].get(FILTER_KEY).is_none());
}

#[test]
fn a_filter_is_sent_in_the_request_body() {
    let dir = tempfile::tempdir().unwrap();
    let (stop, handle) = responder(dir.path().to_path_buf(), |_| ONLY_FAILS_RESULT.to_string());
    let filter = vec![FAILING_TEST.to_string()];
    request_run(
        dir.path(),
        TestPlatform::PlayMode,
        &filter,
        TIMEOUT_SECONDS,
        POLL,
    )
    .unwrap();
    stop.store(true, Ordering::SeqCst);
    let seen = handle.join().unwrap();
    assert_eq!(seen[0][FILTER_KEY][0], FAILING_TEST);
}

#[test]
fn a_bridge_error_is_an_error_and_silence_is_a_timeout() {
    let dir = tempfile::tempdir().unwrap();
    let (stop, handle) = responder(dir.path().to_path_buf(), |_| ERROR_RESULT.to_string());
    let failed = request_run(
        dir.path(),
        TestPlatform::EditMode,
        &[],
        TIMEOUT_SECONDS,
        POLL,
    );
    stop.store(true, Ordering::SeqCst);
    handle.join().unwrap();
    assert!(matches!(failed, Err(UnityError::Bridge { .. })));
    let silent = tempfile::tempdir().unwrap();
    let timed_out = request_run(
        silent.path(),
        TestPlatform::EditMode,
        &[],
        SHORT_TIMEOUT_SECONDS,
        POLL,
    );
    assert!(matches!(timed_out, Err(UnityError::Timeout { .. })));
}

#[test]
fn run_editor_sorts_ko_flaky_and_known_failures() {
    let dir = tempfile::tempdir().unwrap();
    let (stop, handle) = responder(dir.path().to_path_buf(), |body| {
        if body.get(FILTER_KEY).is_some() {
            ONLY_FAILS_RESULT.to_string()
        } else {
            FULL_RESULT.to_string()
        }
    });
    let known = HashSet::from([KNOWN_TEST.to_string()]);
    let report = run_editor(&request(dir.path()), TestPlatform::EditMode, &known).unwrap();
    stop.store(true, Ordering::SeqCst);
    handle.join().unwrap();
    assert_eq!(report.ko, vec![FAILING_TEST]);
    assert_eq!(report.flaky, vec![FLAKY_TEST]);
    assert_eq!(report.known_failures, vec![KNOWN_TEST]);
    assert!(!report.ok);
    assert_eq!((report.total, report.passed, report.skipped), (10, 6, 1));
}
