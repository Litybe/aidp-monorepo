//! `aidp gh workflow-run` against a scripted fake `gh`.

use crate::common;
use aidp_testkit::TempWorkspace;
use common::gh_shim::{install_gh_shim, CALLS_FILE, RULES_FILE};
use common::*;
use serde_json::Value;
use std::fs;
use std::path::PathBuf;
use std::process::Output;

const GH: &str = "gh";
const PATH_VAR: &str = "PATH";
const NEEDLE_DISPATCH: &str = "workflow run ";
const NEEDLE_LIST: &str = "run list";
const NEEDLE_VIEW: &str = "run view 4242";
const NEEDLE_DOWNLOAD: &str = "run download 4242";
const RUN_LISTING: &str = r#"[{"databaseId":4242,"createdAt":"2999-01-01T00:00:00Z"}]"#;
const RUN_URL: &str = "https://github.com/o/r/actions/runs/4242";
const HEAD_SHA: &str = "abc123";
const ARTIFACT_FILE: &str = "result.json";
const ARTIFACT_DIR: &str = "workflow-run-4242";
const ARTIFACT_NAME: &str = "report";
const WORKFLOW: &str = "unity-tests.yml";
const BRANCH: &str = "feat/GH-7";
const FAST_POLL: &str = "0";
const NEEDLE_SHA: &str = "commits/feat/GH-7";
const NEEDLE_COMMIT_LIST: &str = "--commit";
const NEEDLE_ARTIFACTS: &str = "actions/runs/4242/artifacts";
const COMMIT_SHA: &str = "0123456789abcdef0123456789abcdef01234567";
const SUCCESS_LISTING: &str = r#"[{"databaseId":4242,"workflowName":"w","status":"completed","conclusion":"success","headSha":"0123456789abcdef0123456789abcdef01234567","url":"https://github.com/o/r/actions/runs/4242","createdAt":"2026-01-01T00:00:00Z"}]"#;
const ACTIVE_LISTING: &str = r#"[{"databaseId":4242,"workflowName":"w","status":"in_progress","conclusion":"","headSha":"0123456789abcdef0123456789abcdef01234567","url":"https://github.com/o/r/actions/runs/4242","createdAt":"2026-01-01T00:00:00Z"}]"#;

struct FakeGh {
    dir: PathBuf,
    rules: Vec<String>,
}

impl FakeGh {
    fn new(ws: &TempWorkspace) -> Self {
        Self {
            dir: install_gh_shim(ws.path(), ""),
            rules: Vec::new(),
        }
    }

    fn rule(&mut self, needle: &str, stdout: &str) {
        let stdout_path = self.dir.join(format!("out{}.txt", self.rules.len()));
        fs::write(&stdout_path, stdout).expect("write canned stdout");
        self.rules
            .push(format!("{needle}\t0\t{}", stdout_path.display()));
        fs::write(self.dir.join(RULES_FILE), self.rules.join("\n")).expect("write rules");
    }

    fn script_run(&mut self, status: &str, conclusion: &str) {
        self.rule(NEEDLE_DISPATCH, "");
        self.rule(NEEDLE_LIST, RUN_LISTING);
        self.rule(
            NEEDLE_VIEW,
            &format!(
                r#"{{"status":"{status}","conclusion":"{conclusion}","headSha":"{HEAD_SHA}","url":"{RUN_URL}"}}"#
            ),
        );
        self.rule(NEEDLE_DOWNLOAD, "");
    }

    fn calls(&self) -> Vec<String> {
        fs::read_to_string(self.dir.join(CALLS_FILE))
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect()
    }

    fn run(&self, ws: &TempWorkspace, extra: &[&str]) -> Output {
        let existing = std::env::var_os(PATH_VAR).unwrap_or_default();
        let mut paths = vec![self.dir.clone()];
        paths.extend(std::env::split_paths(&existing));
        aidp(ws)
            .env(PATH_VAR, std::env::join_paths(paths).expect("join PATH"))
            .args([
                GH,
                "workflow-run",
                "--workflow",
                WORKFLOW,
                "--poll-seconds",
                FAST_POLL,
            ])
            .args(extra)
            .output()
            .expect("run aidp gh workflow-run")
    }
}

fn stdout_json(output: &Output) -> Value {
    serde_json::from_slice(&output.stdout).expect("stdout is JSON")
}

#[test]
fn a_green_run_reports_its_outputs_and_merges_the_artifact_json() {
    let ws = workspace();
    let mut gh = FakeGh::new(&ws);
    gh.script_run("completed", "success");
    let run_dir = ws.child("runs");
    let artifact_dir = run_dir.join(ARTIFACT_DIR);
    fs::create_dir_all(&artifact_dir).unwrap();
    fs::write(
        artifact_dir.join(ARTIFACT_FILE),
        r#"{"tests":5,"failed":0}"#,
    )
    .unwrap();
    let output = gh.run(
        &ws,
        &[
            "--ref",
            BRANCH,
            "--input",
            "suite=smoke",
            "--artifact",
            ARTIFACT_NAME,
            "--run-dir",
            &run_dir.to_string_lossy(),
        ],
    );
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report = stdout_json(&output);
    assert_eq!(report["run_id"], 4242);
    assert_eq!(report["url"], RUN_URL);
    assert_eq!(report["conclusion"], "success");
    assert_eq!(report["head_sha"], HEAD_SHA);
    assert_eq!(report["passed"], true);
    assert_eq!(report["artifact"]["tests"], 5);
    assert!(report["artifact_dir"]
        .as_str()
        .unwrap()
        .ends_with(ARTIFACT_DIR));
    let calls = gh.calls().join("\n");
    assert!(
        calls.contains("workflow run unity-tests.yml --ref feat/GH-7 -f suite=smoke"),
        "{calls}"
    );
    assert!(
        calls.contains("--branch feat/GH-7 --event workflow_dispatch"),
        "{calls}"
    );
    assert!(calls.contains("run download 4242 -n report -D"), "{calls}");
}

#[test]
fn a_failed_run_is_an_ordinary_output_with_passed_false() {
    let ws = workspace();
    let mut gh = FakeGh::new(&ws);
    gh.script_run("completed", "failure");
    let output = gh.run(&ws, &[]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report = stdout_json(&output);
    assert_eq!(report["conclusion"], "failure");
    assert_eq!(report["passed"], false);
    assert!(report.get("artifact_dir").is_none());
    assert!(gh.calls().iter().all(|call| !call.contains("run download")));
}

#[test]
fn a_run_that_never_finishes_is_a_technical_error() {
    let ws = workspace();
    let mut gh = FakeGh::new(&ws);
    gh.script_run("in_progress", "");
    let output = gh.run(&ws, &["--timeout-minutes", "0"]);
    assert_ne!(output.status.code(), Some(0));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("did not finish within the allowed time"),
        "{stderr}"
    );
}

#[test]
fn a_dispatch_that_creates_no_run_is_an_error() {
    let ws = workspace();
    let mut gh = FakeGh::new(&ws);
    gh.rule(NEEDLE_DISPATCH, "");
    gh.rule(NEEDLE_LIST, "[]");
    let output = gh.run(&ws, &["--timeout-minutes", "0"]);
    assert_ne!(output.status.code(), Some(0));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("not found"), "{stderr}");
}

fn script_reuse(gh: &mut FakeGh, listing: &str, artifacts: &str) {
    gh.rule(NEEDLE_SHA, COMMIT_SHA);
    gh.rule(NEEDLE_COMMIT_LIST, listing);
    gh.rule(NEEDLE_ARTIFACTS, artifacts);
    gh.script_run("completed", "success");
}

fn run_reuse(gh: &FakeGh, ws: &TempWorkspace) -> Output {
    let run_dir = ws.child("runs");
    let artifact_dir = run_dir.join(ARTIFACT_DIR);
    fs::create_dir_all(&artifact_dir).unwrap();
    fs::write(artifact_dir.join(ARTIFACT_FILE), r#"{"tests":7}"#).unwrap();
    gh.run(
        ws,
        &[
            "--ref",
            BRANCH,
            "--artifact",
            ARTIFACT_NAME,
            "--run-dir",
            &run_dir.to_string_lossy(),
        ],
    )
}

fn dispatched(gh: &FakeGh) -> bool {
    gh.calls()
        .iter()
        .any(|call| call.starts_with(NEEDLE_DISPATCH))
}

#[test]
fn a_completed_run_on_the_commit_with_the_artifact_is_reused_without_dispatch() {
    let ws = workspace();
    let mut gh = FakeGh::new(&ws);
    script_reuse(&mut gh, SUCCESS_LISTING, ARTIFACT_NAME);
    let output = run_reuse(&gh, &ws);
    assert_eq!(output.status.code(), Some(0));
    let report = stdout_json(&output);
    assert_eq!(report["run_id"], 4242);
    assert_eq!(report["passed"], true);
    assert_eq!(report["artifact"]["tests"], 7);
    assert!(!dispatched(&gh), "{:?}", gh.calls());
}

#[test]
fn an_active_run_on_the_commit_is_awaited_then_reused() {
    let ws = workspace();
    let mut gh = FakeGh::new(&ws);
    script_reuse(&mut gh, ACTIVE_LISTING, ARTIFACT_NAME);
    let output = run_reuse(&gh, &ws);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(stdout_json(&output)["run_id"], 4242);
    assert!(!dispatched(&gh), "{:?}", gh.calls());
}

#[test]
fn a_run_without_the_artifact_falls_back_to_a_dispatch() {
    let ws = workspace();
    let mut gh = FakeGh::new(&ws);
    script_reuse(&mut gh, SUCCESS_LISTING, "other");
    let output = run_reuse(&gh, &ws);
    assert_eq!(output.status.code(), Some(0));
    assert!(dispatched(&gh), "{:?}", gh.calls());
}

#[test]
fn a_request_with_inputs_never_looks_for_a_run_to_reuse() {
    let ws = workspace();
    let mut gh = FakeGh::new(&ws);
    script_reuse(&mut gh, SUCCESS_LISTING, ARTIFACT_NAME);
    let run_dir = ws.child("runs");
    fs::create_dir_all(run_dir.join(ARTIFACT_DIR)).unwrap();
    let output = gh.run(
        &ws,
        &[
            "--ref",
            BRANCH,
            "--input",
            "suite=smoke",
            "--artifact",
            ARTIFACT_NAME,
            "--run-dir",
            &run_dir.to_string_lossy(),
        ],
    );
    assert_eq!(output.status.code(), Some(0));
    assert!(dispatched(&gh));
    assert!(gh.calls().iter().all(|call| !call.starts_with("api ")));
}

#[test]
fn a_successful_run_of_another_workflow_on_the_commit_is_reused_without_workflow_filter() {
    let ws = workspace();
    let mut gh = FakeGh::new(&ws);
    script_reuse(
        &mut gh,
        &SUCCESS_LISTING.replace("\"w\"", "\"PR checks\""),
        ARTIFACT_NAME,
    );
    let output = run_reuse(&gh, &ws);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(stdout_json(&output)["run_id"], 4242);
    assert!(!dispatched(&gh), "{:?}", gh.calls());
    let listing = gh
        .calls()
        .into_iter()
        .find(|call| call.contains(NEEDLE_COMMIT_LIST))
        .unwrap();
    assert!(!listing.contains("--workflow"), "{listing}");
}

#[test]
fn a_failed_run_on_the_commit_is_never_reused() {
    let ws = workspace();
    let mut gh = FakeGh::new(&ws);
    script_reuse(
        &mut gh,
        &SUCCESS_LISTING.replace("\"success\"", "\"failure\""),
        ARTIFACT_NAME,
    );
    let output = run_reuse(&gh, &ws);
    assert_eq!(output.status.code(), Some(0));
    assert!(dispatched(&gh), "{:?}", gh.calls());
}
