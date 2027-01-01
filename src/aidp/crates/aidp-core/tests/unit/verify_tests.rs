use super::*;
use crate::models::run_state::StageStatus;

use std::collections::BTreeMap;

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/verify"
    ))
    .join(name)
}

// Derives `stage_dir` from the output path's own parent — more faithful to
// the real invariant anyway (an output always lives under the stage_dir of
// ITS OWN stage) than the old hardcoded `std::env::temp_dir()`, which broke
// for the tests below that pass a committed fixture path instead.
fn stage_with_output(name: &str, path: PathBuf) -> StageState {
    let stage_dir = path
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(std::env::temp_dir);
    stage_with_output_and_dir(name, path, stage_dir)
}

fn stage_with_output_and_dir(name: &str, path: PathBuf, stage_dir: PathBuf) -> StageState {
    let mut outputs = BTreeMap::new();
    outputs.insert(name.to_string(), path);
    StageState {
        name: "code".into(),
        status: StageStatus::Success,
        stage_dir,
        outputs,
        ..Default::default()
    }
}

#[test]
fn it_truncated_plan_reports_unbalanced_fence() {
    let stage = stage_with_output("plan", fixture("truncated-plan.md"));
    let verdicts = verify_outputs(&stage);
    assert_eq!(verdicts.len(), 1);
    assert!(
        verdicts[0]
            .signals
            .iter()
            .any(|s| s == "unbalanced-code-fence"),
        "got: {:?}",
        verdicts[0].signals
    );
}

#[test]
fn it_refusal_summary_reports_refusal_pattern() {
    let stage = stage_with_output("summary", fixture("refusal-summary.md"));
    let verdicts = verify_outputs(&stage);
    assert_eq!(verdicts.len(), 1);
    assert!(
        verdicts[0].signals.iter().any(|s| s == "refusal-pattern"),
        "got: {:?}",
        verdicts[0].signals
    );
}

#[test]
fn it_broken_json_reports_invalid_json() {
    let stage = stage_with_output("plan", fixture("broken.json"));
    let verdicts = verify_outputs(&stage);
    assert_eq!(verdicts.len(), 1);
    assert!(
        verdicts[0]
            .signals
            .iter()
            .any(|s| s.starts_with("invalid-json")),
        "got: {:?}",
        verdicts[0].signals
    );
}

#[test]
fn a_missing_file_is_reported_not_panicked_on() {
    let stage = stage_with_output(
        "ghost",
        std::env::temp_dir().join("aidp-verify-ghost-does-not-exist.md"),
    );
    let verdicts = verify_outputs(&stage);
    assert_eq!(verdicts.len(), 1);
    assert!(verdicts[0]
        .signals
        .iter()
        .any(|s| s.starts_with("missing-or-unreadable")));
}

#[test]
fn a_healthy_output_earns_no_verdict() {
    let dir = std::env::temp_dir().join(format!("aidp-verify-clean-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join("summary.md");
    std::fs::write(
        &p,
        "# Summary\n\nThe handler now validates the payload before publishing \
         the event, and the new unit tests cover both the happy path and the \
         two rejection cases.\n",
    )
    .unwrap();
    let stage = stage_with_output("summary", p);
    let verdicts = verify_outputs(&stage);
    assert!(verdicts.is_empty(), "got: {verdicts:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_healthy_json_output_earns_no_verdict() {
    let dir = std::env::temp_dir().join(format!("aidp-verify-cleanjson-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join("changed-files.json");
    std::fs::write(&p, r#"{"files": ["src/a.rs", "src/b.rs"]}"#).unwrap();
    let stage = stage_with_output("changed-files", p);
    let verdicts = verify_outputs(&stage);
    assert!(verdicts.is_empty(), "got: {verdicts:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn degenerate_repetition_is_detected() {
    let dir = std::env::temp_dir().join(format!("aidp-verify-degenerate-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join("summary.md");
    let body = "I did the thing.\n".repeat(12);
    std::fs::write(&p, body).unwrap();
    let stage = stage_with_output("summary", p);
    let verdicts = verify_outputs(&stage);
    assert_eq!(verdicts.len(), 1);
    assert!(
        verdicts[0]
            .signals
            .iter()
            .any(|s| s.starts_with("degenerate-repetition")),
        "got: {:?}",
        verdicts[0].signals
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
/// An output escaping its own `stage_dir` is flagged `out-of-scope` and never opened.
fn an_output_outside_stage_dir_is_flagged_without_reading_it() {
    let foreign = tempfile::tempdir().unwrap();
    let stage =
        stage_with_output_and_dir("plan", fixture("broken.json"), foreign.path().to_path_buf());
    let verdicts = verify_outputs(&stage);
    assert_eq!(verdicts.len(), 1, "got: {verdicts:?}");
    assert!(
        verdicts[0]
            .signals
            .iter()
            .any(|s| s.starts_with("out-of-scope")),
        "got: {:?}",
        verdicts[0].signals
    );
    assert!(
        !verdicts[0]
            .signals
            .iter()
            .any(|s| s.starts_with("invalid-json")),
        "verify_one must never have read the file: {:?}",
        verdicts[0].signals
    );
}

#[test]
fn too_short_output_is_flagged() {
    let dir = std::env::temp_dir().join(format!("aidp-verify-short-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join("summary.md");
    std::fs::write(&p, "ok").unwrap();
    let stage = stage_with_output("summary", p);
    let verdicts = verify_outputs(&stage);
    assert_eq!(verdicts.len(), 1);
    assert!(verdicts[0]
        .signals
        .iter()
        .any(|s| s.starts_with("too-short")));
    let _ = std::fs::remove_dir_all(&dir);
}
