use super::*;
use crate::models::constants::bridge::{TEST_REQUESTS_DIR, TEST_RESULTS_DIR};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

const POLL_MILLIS: u64 = 10;
const TIMEOUT_SECONDS: u64 = 10;
const GREEN_RESULT: &str = r#"{"total":4,"passed":4,"failed":0}"#;
const EMPTY_RESULT: &str = r#"{"total":0,"passed":0,"failed":0}"#;
const KNOWN_FILE: &str = "known.txt";
const EDIT_FILE: &str = "unity-tests-EditMode.json";
const PLAY_FILE: &str = "unity-tests-PlayMode.json";
const REPORT_KEYS: [&str; 11] = [
    "schema",
    "platform",
    "ok",
    "total",
    "passed",
    "skipped",
    "ko",
    "flaky",
    "known_failures",
    "infra_error",
    "seconds",
];
const MISSING_EDITOR: &str = "no-such-unity-editor";

fn answer_every_request(
    project: std::path::PathBuf,
    result: &'static str,
) -> (Arc<AtomicBool>, std::thread::JoinHandle<()>) {
    let stop = Arc::new(AtomicBool::new(false));
    let flag = stop.clone();
    let handle = std::thread::spawn(move || {
        let base = TEST_RESULTS_DIR
            .iter()
            .fold(project, |path, part| path.join(part));
        while !flag.load(Ordering::SeqCst) {
            if let Ok(entries) = std::fs::read_dir(base.join(TEST_REQUESTS_DIR)) {
                for entry in entries.flatten() {
                    let name = entry.file_name();
                    if !name.to_string_lossy().ends_with(".json") {
                        continue;
                    }
                    let _ = std::fs::write(base.join(&name), result);
                }
            }
            std::thread::sleep(Duration::from_millis(POLL_MILLIS));
        }
    });
    (stop, handle)
}

fn request(dir: &std::path::Path, mode: TestMode, platform: TestPlatform) -> TestRunRequest {
    let mut request = TestRunRequest::new(mode, platform, dir.to_path_buf(), dir.join("out"));
    request.timeout_seconds = TIMEOUT_SECONDS;
    request.poll_millis = POLL_MILLIS;
    request
}

#[test]
fn editor_mode_all_writes_one_schema_1_file_per_platform() {
    let dir = tempfile::tempdir().unwrap();
    let (stop, handle) = answer_every_request(dir.path().to_path_buf(), GREEN_RESULT);
    let mut run = request(dir.path(), TestMode::Editor, TestPlatform::All);
    run.known_failures = Some(dir.path().join(KNOWN_FILE));
    let summary = run_tests(&run).unwrap();
    stop.store(true, Ordering::SeqCst);
    handle.join().unwrap();
    assert!(summary.ok);
    assert_eq!(summary.reports.len(), 2);
    for file in [EDIT_FILE, PLAY_FILE] {
        let text = std::fs::read_to_string(dir.path().join("out").join(file)).unwrap();
        let value: serde_json::Value = serde_json::from_str(&text).unwrap();
        let keys: Vec<&str> = value
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        for key in REPORT_KEYS {
            assert!(keys.contains(&key), "missing {key}");
        }
        assert_eq!(keys.len(), REPORT_KEYS.len());
        assert_eq!(value["schema"], 1);
        assert_eq!(value["total"], 4);
        assert!(value["infra_error"].is_null());
    }
}

#[test]
fn a_run_without_any_test_is_not_ok() {
    let dir = tempfile::tempdir().unwrap();
    let (stop, handle) = answer_every_request(dir.path().to_path_buf(), EMPTY_RESULT);
    let run = request(dir.path(), TestMode::Editor, TestPlatform::All);
    let summary = run_tests(&run).unwrap();
    stop.store(true, Ordering::SeqCst);
    handle.join().unwrap();
    assert!(!summary.ok);
    let text = std::fs::read_to_string(dir.path().join("out").join(PLAY_FILE)).unwrap();
    assert!(text.contains(NO_TEST_RAN));
}

#[test]
fn a_batch_run_that_cannot_start_is_an_infra_error_report() {
    let dir = tempfile::tempdir().unwrap();
    let mut run = request(dir.path(), TestMode::Batch, TestPlatform::EditMode);
    run.editor = Some(dir.path().join(MISSING_EDITOR));
    let summary = run_tests(&run).unwrap();
    assert!(!summary.ok);
    assert!(summary.reports[0].infra_error.is_some());
    assert!(dir.path().join("out").join(EDIT_FILE).exists());
}
