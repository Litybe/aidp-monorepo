//! `aidp gh pr-policy` against a scripted fake `gh`: the policy of the default branch decides.

use crate::common;
use aidp_testkit::TempWorkspace;
use common::gh_shim::{install_gh_shim, CALLS_FILE, RULES_FILE};
use common::*;
use serde::Serialize;
use serde_json::Value;
use std::fs;
use std::path::PathBuf;
use std::process::Output;

const GH: &str = "gh";
const VERB: &str = "pr-policy";
const PATH_VAR: &str = "PATH";
const REPO_FLAG: &str = "--repo";
const REPO_SLUG: &str = "owner/name";
const PR_NUMBER: &str = "123";
const CODE_REVIEW_FLAG: &str = "--code-review";
const CLASSIFIER_FLAG: &str = "--classifier";
const REVIEWED_SHA_FLAG: &str = "--reviewed-sha";
const OTHER_SHA: &str = "moved999";
const HEAD_SHA_UPPERCASE: &str = "ABC123";
const PASS: &str = "pass";
const FAIL: &str = "fail";
const PULL_REQUEST: &str =
    include_str!("../../aidp-integrations/tests/unit/fixtures/pr_policy/pull_request.json");
const SOLO_POLICY: &str = include_str!("../../aidp-flows/tests/fixtures/policy/solo.yaml");
const OBSERVE_POLICY: &str = include_str!("../../aidp-flows/tests/fixtures/policy/starter.yaml");
const BROKEN_POLICY: &str = "version: 1\nrules: []\nmodes: observe\n";
const CODE_FILE: &str =
    r#"{"path":"Assets/Scripts/Player.cs","status":"modified","previous":null}"#;
const WORKFLOW_FILE: &str =
    r#"{"path":".github/workflows/pr-checks.yml","status":"modified","previous":null}"#;
const NEEDLE_GRAPHQL: &str = "graphql";
const NEEDLE_FILES: &str = "pulls/123/files";
const NEEDLE_POLICY: &str = "contents/.claude/approvals.yml?ref=trunk";
const NEEDLE_CONTENTS: &str = "contents/";
const NEEDLE_NEUTRAL_POLICY: &str = "contents/.aidp/approvals.yml?ref=trunk";
const NEEDLE_NEUTRAL_FOLDER: &str = "contents/.aidp/";
const NOT_FOUND: &str = "HTTP 404";
const SERVER_ERROR: &str = "HTTP 502";
const CUSTOM_POLICY: &str = include_str!("../../aidp-flows/tests/fixtures/policy/reviewer.yaml");
const BAD_REVIEWER_POLICY: &str =
    "version: 1\nai_reviewer: { logins: [] }\nrules:\n  - { purpose: p, paths: [\"**\"], verdict: { ai_review: approves } }\n";
const TITLE_KEY: &str = "title";
const CUSTOM_REVIEW_CHECK: &str = "gamma/review";
const NEUTRAL_POLICY_PATH: &str = ".aidp/approvals.yml";
const DEFAULT_BRANCH: &str = "trunk";
const REFUSED_EXIT: i32 = 1;
const UPSTREAM_EXIT: i32 = 5;
const USAGE_EXIT: i32 = 7;
const AUTO_MERGE_KEY: &str = "auto_merge";
const CLAUDE_APPROVES_KEY: &str = "claude_approves";
const AI_REVIEWER_APPROVES_KEY: &str = "ai_reviewer_approves";
const FOUND_KEY: &str = "found";
const PATH_KEY: &str = "path";
const HEAD_SHA_KEY: &str = "head_sha";
const ERROR_KEY: &str = "error";
const CHECK_KEY: &str = "check";
const MODE_KEY: &str = "mode";
const HEAD_SHA: &str = "abc123";
const POLICY_PATH: &str = ".claude/approvals.yml";

#[derive(Serialize)]
struct Branch {
    name: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Repository {
    default_branch_ref: Branch,
    pull_request: Value,
}

#[derive(Serialize)]
struct Data {
    repository: Repository,
}

#[derive(Serialize)]
struct GraphqlEnvelope {
    data: Data,
}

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

    fn rule(&mut self, needle: &str, exit_code: i32, stdout: &str) {
        self.scripted(needle, exit_code, stdout, "");
    }

    fn fail(&mut self, needle: &str, stderr: &str) {
        self.scripted(needle, REFUSED_EXIT, "", stderr);
    }

    fn scripted(&mut self, needle: &str, exit_code: i32, stdout: &str, stderr: &str) {
        let stdout_path = self.dir.join(format!("out{}.txt", self.rules.len()));
        let stderr_path = self.dir.join(format!("err{}.txt", self.rules.len()));
        fs::write(&stdout_path, stdout).expect("write canned stdout");
        fs::write(&stderr_path, stderr).expect("write canned stderr");
        self.rules.push(format!(
            "{needle}\t{exit_code}\t{}\t{}",
            stdout_path.display(),
            stderr_path.display()
        ));
        fs::write(self.dir.join(RULES_FILE), self.rules.join("\n")).expect("write rules");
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
            .args([GH, VERB, PR_NUMBER, REPO_FLAG, REPO_SLUG])
            .args(extra)
            .output()
            .expect("run aidp gh pr-policy")
    }
}

fn graphql_payload() -> String {
    serde_json::to_string(&GraphqlEnvelope {
        data: Data {
            repository: Repository {
                default_branch_ref: Branch {
                    name: DEFAULT_BRANCH,
                },
                pull_request: serde_json::from_str(PULL_REQUEST).expect("fixture is JSON"),
            },
        },
    })
    .expect("envelope serializes")
}

fn gh_with(ws: &TempWorkspace, files: &str, policy: Option<&str>) -> FakeGh {
    let mut gh = FakeGh::new(ws);
    gh.rule(NEEDLE_GRAPHQL, 0, &graphql_payload());
    gh.rule(NEEDLE_FILES, 0, files);
    gh.fail(NEEDLE_NEUTRAL_FOLDER, NOT_FOUND);
    match policy {
        Some(text) => gh.rule(NEEDLE_POLICY, 0, text),
        None => gh.fail(NEEDLE_CONTENTS, SERVER_ERROR),
    }
    gh
}

fn stdout_json(output: &Output) -> Value {
    serde_json::from_slice(&output.stdout).expect("stdout is JSON")
}

/// An enforced policy and a passing review: the policy of the default branch allows the merge.
#[test]
fn a_passing_review_allows_the_merge_under_an_enforced_policy() {
    let ws = workspace();
    let gh = gh_with(&ws, CODE_FILE, Some(SOLO_POLICY));
    let output = gh.run(&ws, &[CODE_REVIEW_FLAG, PASS]);
    assert_eq!(output.status.code(), Some(0));
    let report = stdout_json(&output);
    assert_eq!(report[FOUND_KEY], true);
    assert_eq!(report[PATH_KEY], POLICY_PATH);
    assert_eq!(report[HEAD_SHA_KEY], HEAD_SHA);
    assert_eq!(report[ERROR_KEY], Value::Null);
    assert_eq!(report[CHECK_KEY], PASS);
    assert_eq!(report[CLAUDE_APPROVES_KEY], true);
    assert_eq!(report[AUTO_MERGE_KEY], true);
    assert!(gh.calls().iter().any(|call| call.contains(NEEDLE_POLICY)));
}

/// A failing review, no review at all, or a sensitive path: nothing merges by itself.
#[test]
fn a_failing_or_missing_review_and_a_sensitive_path_never_merge() {
    let ws = workspace();
    let gh = gh_with(&ws, CODE_FILE, Some(SOLO_POLICY));
    assert_eq!(
        stdout_json(&gh.run(&ws, &[CODE_REVIEW_FLAG, FAIL]))[AUTO_MERGE_KEY],
        false
    );
    assert_eq!(stdout_json(&gh.run(&ws, &[]))[AUTO_MERGE_KEY], false);
    let other = workspace();
    let sensitive = gh_with(
        &other,
        &format!("{CODE_FILE}\n{WORKFLOW_FILE}\n"),
        Some(SOLO_POLICY),
    );
    let report = stdout_json(&sensitive.run(&other, &[CODE_REVIEW_FLAG, PASS]));
    assert_eq!(report[CLAUDE_APPROVES_KEY], false);
    assert_eq!(report[AUTO_MERGE_KEY], false);
}

/// Observe mode reports what the policy would decide and never allows the merge.
#[test]
fn observe_mode_reports_the_decision_without_allowing_the_merge() {
    let ws = workspace();
    let gh = gh_with(&ws, CODE_FILE, Some(OBSERVE_POLICY));
    let report = stdout_json(&gh.run(&ws, &[CODE_REVIEW_FLAG, PASS]));
    assert_eq!(report[MODE_KEY], "observe");
    assert_eq!(report[CLAUDE_APPROVES_KEY], true);
    assert_eq!(report[AUTO_MERGE_KEY], false);
}

/// A policy file that does not parse decides nothing and says why.
#[test]
fn a_refused_policy_file_is_reported_and_allows_nothing() {
    let ws = workspace();
    let gh = gh_with(&ws, CODE_FILE, Some(BROKEN_POLICY));
    let output = gh.run(&ws, &[CODE_REVIEW_FLAG, PASS]);
    assert_eq!(output.status.code(), Some(0));
    let report = stdout_json(&output);
    assert_eq!(report[FOUND_KEY], true);
    assert_eq!(report[CHECK_KEY], FAIL);
    assert_eq!(report[AUTO_MERGE_KEY], false);
    assert!(report[ERROR_KEY]
        .as_str()
        .expect("error text")
        .contains("modes"));
}

/// A policy file that cannot be read is an upstream failure, never a missing policy.
#[test]
fn an_unreadable_policy_file_fails_instead_of_deciding() {
    let ws = workspace();
    let gh = gh_with(&ws, CODE_FILE, None);
    let output = gh.run(&ws, &[CODE_REVIEW_FLAG, PASS]);
    assert_eq!(output.status.code(), Some(UPSTREAM_EXIT));
    assert!(output.stdout.is_empty());
}

/// A classifier given without a value is a usage fault.
#[test]
fn a_malformed_classifier_is_a_usage_fault() {
    let ws = workspace();
    let gh = gh_with(&ws, CODE_FILE, Some(SOLO_POLICY));
    let output = gh.run(&ws, &[CLASSIFIER_FLAG, "repo/change_risk"]);
    assert_eq!(output.status.code(), Some(USAGE_EXIT));
}

/// A review of another commit than the head is no answer; the same commit, in any case, counts.
#[test]
fn a_review_of_another_commit_than_the_head_gives_no_answer() {
    let ws = workspace();
    let gh = gh_with(&ws, CODE_FILE, Some(SOLO_POLICY));
    let stale = gh.run(&ws, &[CODE_REVIEW_FLAG, PASS, REVIEWED_SHA_FLAG, OTHER_SHA]);
    assert_eq!(stale.status.code(), Some(0));
    assert_eq!(stdout_json(&stale)[AUTO_MERGE_KEY], false);
    for sha in [HEAD_SHA, HEAD_SHA_UPPERCASE] {
        let current = gh.run(&ws, &[CODE_REVIEW_FLAG, PASS, REVIEWED_SHA_FLAG, sha]);
        assert_eq!(stdout_json(&current)[AUTO_MERGE_KEY], true, "{sha}");
    }
}

/// The neutral policy file wins over the legacy one, and the report says which was read.
#[test]
fn the_neutral_policy_file_wins_over_the_legacy_one() {
    let ws = workspace();
    let mut gh = FakeGh::new(&ws);
    gh.rule(NEEDLE_GRAPHQL, 0, &graphql_payload());
    gh.rule(NEEDLE_FILES, 0, CODE_FILE);
    gh.rule(NEEDLE_NEUTRAL_POLICY, 0, SOLO_POLICY);
    gh.rule(NEEDLE_POLICY, 0, BROKEN_POLICY);
    let report = stdout_json(&gh.run(&ws, &[CODE_REVIEW_FLAG, PASS]));
    assert_eq!(report[PATH_KEY], NEUTRAL_POLICY_PATH);
    assert_eq!(report[ERROR_KEY], Value::Null);
    assert_eq!(report[AUTO_MERGE_KEY], true);
    assert_eq!(report[AI_REVIEWER_APPROVES_KEY], true);
    assert_eq!(report[CLAUDE_APPROVES_KEY], true);
}

/// The reviewer is declared in the policy file: its own check answers `--code-review`.
#[test]
fn the_reviewer_declared_in_the_policy_file_decides() {
    let ws = workspace();
    let gh = gh_with(&ws, CODE_FILE, Some(CUSTOM_POLICY));
    let report = stdout_json(&gh.run(&ws, &[CODE_REVIEW_FLAG, PASS]));
    assert_eq!(report[ERROR_KEY], Value::Null);
    assert_eq!(report[AUTO_MERGE_KEY], true);
    assert_eq!(report[TITLE_KEY], "Approved by Gamma");
    let other = stdout_json(&gh.run(
        &ws,
        &[CLASSIFIER_FLAG, &format!("{CUSTOM_REVIEW_CHECK}={PASS}")],
    ));
    assert_eq!(other[AUTO_MERGE_KEY], true);
}

/// A bad reviewer block refuses the whole policy: check fails, nothing merges.
#[test]
fn an_invalid_reviewer_block_refuses_the_policy_and_allows_nothing() {
    let ws = workspace();
    let gh = gh_with(&ws, CODE_FILE, Some(BAD_REVIEWER_POLICY));
    let report = stdout_json(&gh.run(&ws, &[CODE_REVIEW_FLAG, PASS]));
    assert_eq!(report[FOUND_KEY], true);
    assert_eq!(report[CHECK_KEY], FAIL);
    assert_eq!(report[AUTO_MERGE_KEY], false);
    assert_eq!(report[AI_REVIEWER_APPROVES_KEY], false);
    assert!(report[ERROR_KEY]
        .as_str()
        .expect("error text")
        .contains("ai_reviewer.logins"));
}

/// A 404 on the neutral file falls through to the legacy one.
#[test]
fn a_missing_neutral_file_falls_back_to_the_legacy_one() {
    let ws = workspace();
    let gh = gh_with(&ws, CODE_FILE, Some(SOLO_POLICY));
    let report = stdout_json(&gh.run(&ws, &[CODE_REVIEW_FLAG, PASS]));
    assert_eq!(report[PATH_KEY], POLICY_PATH);
    let calls = gh.calls();
    assert!(calls
        .iter()
        .any(|call| call.contains(NEEDLE_NEUTRAL_FOLDER)));
    assert!(calls.iter().any(|call| call.contains(NEEDLE_POLICY)));
}

/// A neutral file that is found shadows the legacy location: it is never probed.
#[test]
fn a_found_neutral_file_never_probes_the_legacy_location() {
    let ws = workspace();
    let mut gh = FakeGh::new(&ws);
    gh.rule(NEEDLE_GRAPHQL, 0, &graphql_payload());
    gh.rule(NEEDLE_FILES, 0, CODE_FILE);
    gh.rule(NEEDLE_NEUTRAL_POLICY, 0, SOLO_POLICY);
    gh.fail(NEEDLE_POLICY, SERVER_ERROR);
    let report = stdout_json(&gh.run(&ws, &[CODE_REVIEW_FLAG, PASS]));
    assert_eq!(report[PATH_KEY], NEUTRAL_POLICY_PATH);
    assert_eq!(report[AUTO_MERGE_KEY], true);
    assert!(!gh.calls().iter().any(|call| call.contains(NEEDLE_POLICY)));
}

/// A non-404 failure on the neutral probe fails closed and never falls through to the legacy file.
#[test]
fn an_unreadable_neutral_file_fails_without_reading_the_legacy_one() {
    let ws = workspace();
    let mut gh = FakeGh::new(&ws);
    gh.rule(NEEDLE_GRAPHQL, 0, &graphql_payload());
    gh.rule(NEEDLE_FILES, 0, CODE_FILE);
    gh.fail(NEEDLE_NEUTRAL_FOLDER, SERVER_ERROR);
    gh.rule(NEEDLE_POLICY, 0, SOLO_POLICY);
    let output = gh.run(&ws, &[CODE_REVIEW_FLAG, PASS]);
    assert_eq!(output.status.code(), Some(UPSTREAM_EXIT));
    assert!(output.stdout.is_empty());
    assert!(!gh.calls().iter().any(|call| call.contains(NEEDLE_POLICY)));
}

/// A non-404 failure on the legacy probe, the neutral one being absent, fails closed.
#[test]
fn an_unreadable_legacy_file_fails_when_the_neutral_one_is_absent() {
    let ws = workspace();
    let mut gh = FakeGh::new(&ws);
    gh.rule(NEEDLE_GRAPHQL, 0, &graphql_payload());
    gh.rule(NEEDLE_FILES, 0, CODE_FILE);
    gh.fail(NEEDLE_NEUTRAL_FOLDER, NOT_FOUND);
    gh.fail(NEEDLE_POLICY, SERVER_ERROR);
    let output = gh.run(&ws, &[CODE_REVIEW_FLAG, PASS]);
    assert_eq!(output.status.code(), Some(UPSTREAM_EXIT));
    assert!(output.stdout.is_empty());
}
