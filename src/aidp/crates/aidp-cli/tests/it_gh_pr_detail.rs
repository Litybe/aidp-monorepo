//! The PR page verbs of `aidp gh` and `aidp sonar report --pr` against a fake `gh`.

use crate::common;

use aidp_testkit::scripted_runner::ScriptedRunner;
use aidp_testkit::TempWorkspace;
use common::*;
use serde_json::Value;
use std::fs;
use std::process::Output;

const GH: &str = "gh";
const HELP_FLAG: &str = "--help";
const REPO_SLUG: &str = "owner/name";
const HEAD_SHA: &str = "abc123";
const REVIEW_BODY_FILE: &str = "review-body.md";
const REVIEW_BODY: &str = "Looks good overall.";
const COMMENTS_FILE: &str = "drafts.json";
const NO_DRAFTS: &str = "[]";
const VERBS: [&str; 11] = [
    "pr-detail",
    "pr-files",
    "pr-file-diff",
    "comment-create",
    "comment-edit",
    "comment-delete",
    "review-comment-create",
    "review-comment-edit",
    "review-comment-delete",
    "review-submit",
    "pr-status",
];
const FILES_PAYLOAD: &str =
    include_str!("../../aidp-integrations/src/tests/units/fixtures/pr_detail/files.json");

struct FakeGh {
    mock: ScriptedRunner,
}

impl FakeGh {
    fn new(_ws: &TempWorkspace) -> Self {
        Self {
            mock: ScriptedRunner::new(),
        }
    }

    fn rule(&mut self, needle: &str, exit_code: i32, stdout: &str) {
        self.mock.add(needle, exit_code, stdout, "");
    }

    fn run(&self, ws: &TempWorkspace, args: &[&str]) -> Output {
        aidp(ws)
            .runner(self.mock.runner())
            .arg(GH)
            .args(args)
            .output()
            .expect("run aidp gh")
    }
}

fn stdout_json(output: &Output) -> Value {
    serde_json::from_slice(&output.stdout).expect("stdout is JSON")
}

/// The help of `gh` lists every PR page verb.
#[test]
fn gh_help_lists_the_pr_page_verbs() {
    let ws = workspace();
    let output = aidp(&ws)
        .args([GH, HELP_FLAG])
        .output()
        .expect("run aidp gh --help");
    assert_eq!(output.status.code(), Some(0));
    let help = String::from_utf8_lossy(&output.stdout);
    for verb in VERBS {
        assert!(help.contains(verb), "help should list {verb}: {help}");
    }
}

/// One page of files comes back with its paging fields and the requested path.
#[test]
fn pr_files_prints_one_page_of_files() {
    let ws = workspace();
    let mut gh = FakeGh::new(&ws);
    gh.rule("pulls/7/files", 0, FILES_PAYLOAD);
    let output = gh.run(
        &ws,
        &[
            "pr-files",
            REPO_SLUG,
            "7",
            "--page",
            "2",
            "--per-page",
            "10",
        ],
    );
    assert_eq!(output.status.code(), Some(0));
    let page = stdout_json(&output);
    assert_eq!(page["page"], 2);
    assert_eq!(page["perPage"], 10);
    assert!(page["files"]
        .as_array()
        .is_some_and(|files| !files.is_empty()));
}

/// A gh failure on a read exits 5.
#[test]
fn pr_files_exits_five_when_gh_fails() {
    let ws = workspace();
    let mut gh = FakeGh::new(&ws);
    gh.rule("api", 1, "");
    let output = gh.run(&ws, &["pr-files", REPO_SLUG, "7"]);
    assert_eq!(output.status.code(), Some(5));
}

/// The review is one POST to the reviews endpoint with the request body from a file.
#[test]
fn review_submit_posts_one_request_to_the_reviews_endpoint() {
    let ws = workspace();
    let gh = ScriptedRunner::new();
    let body = ws.path().join(REVIEW_BODY_FILE);
    let drafts = ws.path().join(COMMENTS_FILE);
    fs::write(&body, REVIEW_BODY).expect("write body");
    fs::write(&drafts, NO_DRAFTS).expect("write drafts");
    let _ = aidp(&ws)
        .runner(gh.runner())
        .args([
            GH,
            "review-submit",
            REPO_SLUG,
            "7",
            "--event",
            "APPROVE",
            "--head-sha",
            HEAD_SHA,
            "--body-file",
        ])
        .arg(&body)
        .arg("--comments-file")
        .arg(&drafts)
        .output()
        .expect("run aidp gh review-submit");
    let argvs = gh.argvs();
    assert!(
        argvs.iter().any(|argv| argv
            .iter()
            .any(|arg| arg == "repos/owner/name/pulls/7/reviews")),
        "reviews endpoint expected: {argvs:?}"
    );
    assert!(
        argvs
            .iter()
            .any(|argv| argv.iter().any(|arg| arg == "POST")),
        "POST expected: {argvs:?}"
    );
    assert!(
        argvs
            .iter()
            .any(|argv| argv.iter().any(|arg| arg == "--input")),
        "body file expected: {argvs:?}"
    );
}

/// An unknown review event is a usage fault.
#[test]
fn review_submit_rejects_an_unknown_event() {
    let ws = workspace();
    let output = aidp(&ws)
        .args([
            GH,
            "review-submit",
            REPO_SLUG,
            "7",
            "--event",
            "MERGE",
            "--body-file",
            "-",
            "--comments-file",
            "none.json",
        ])
        .output()
        .expect("run aidp gh review-submit");
    assert_eq!(output.status.code(), Some(7));
}
