use super::*;
use crate::gh::with_runner;
use crate::models::enums::workflow_conclusion::WorkflowConclusion;
use aidp_core::models::process::ScriptedOutput;
use aidp_testkit::scripted_runner::ScriptedRunner;
use serde_json::json;
use std::fs;
use tempfile::TempDir;

const WORKFLOW: &str = "unity-tests.yml";
const BRANCH: &str = "feat/GH-7";
const RUN_ID: u64 = 4242;

fn request(git_ref: Option<&str>, inputs: &[&str]) -> WorkflowRunRequest {
    WorkflowRunRequest {
        workflow: WORKFLOW.to_string(),
        repo: None,
        git_ref: git_ref.map(str::to_string),
        inputs: inputs.iter().map(|input| input.to_string()).collect(),
        artifact: None,
        download_root: PathBuf::new(),
        timeout: Duration::ZERO,
        poll_interval: Duration::ZERO,
    }
}

fn listing(database_id: u64, created_at: &str) -> WorkflowRunListing {
    WorkflowRunListing {
        database_id,
        created_at: created_at.to_string(),
    }
}

#[test]
fn dispatch_passes_the_ref_and_one_field_per_input() {
    let args = dispatch_args(&request(Some(BRANCH), &["suite=smoke", "retries=2"]));
    assert_eq!(
        args,
        [
            "workflow",
            "run",
            WORKFLOW,
            "--ref",
            BRANCH,
            "-f",
            "suite=smoke",
            "-f",
            "retries=2"
        ]
    );
}

#[test]
fn dispatch_defaults_to_main() {
    let args = dispatch_args(&request(None, &[]));
    assert_eq!(args[3..], ["--ref", "main"]);
}

#[test]
fn list_filters_on_workflow_branch_and_dispatch_event() {
    let args = list_args(&request(Some(BRANCH), &[])).join(" ");
    assert!(
        args.contains("--workflow unity-tests.yml --branch feat/GH-7 --event workflow_dispatch")
    );
}

#[test]
fn an_input_without_a_key_is_refused() {
    assert!(validate_inputs(&["suite=smoke".to_string(), "empty=".to_string()]).is_ok());
    for bad in ["novalue", "=x"] {
        assert!(validate_inputs(&[bad.to_string()]).is_err(), "{bad}");
    }
}

#[test]
fn the_newest_run_created_after_the_launch_is_picked() {
    let since = DateTime::parse_from_rfc3339("2026-12-10T10:00:00Z")
        .unwrap()
        .with_timezone(&Utc);
    let listings = [
        listing(1, "2026-12-10T09:00:00Z"),
        listing(2, "2026-12-10T10:00:05Z"),
        listing(3, "2026-12-10T10:00:09Z"),
    ];
    assert_eq!(
        newest_run_since(&listings, since).map(|run| run.database_id),
        Some(3)
    );
    assert_eq!(newest_run_since(&listings[..1], since), None);
}

#[test]
fn artifact_json_files_are_merged() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("a.json"), json!({"passed": 3}).to_string()).unwrap();
    fs::write(dir.path().join("b.json"), json!({"failed": 0}).to_string()).unwrap();
    fs::write(dir.path().join("list.json"), json!([1, 2]).to_string()).unwrap();
    fs::write(dir.path().join("notes.txt"), "ignored").unwrap();
    let merged = merge_json_files(dir.path()).unwrap();
    assert_eq!(
        merged,
        Some(json!({"passed": 3, "failed": 0, "list": [1, 2]}))
    );
}

#[test]
fn an_artifact_without_json_has_no_content() {
    let dir = TempDir::new().unwrap();
    assert_eq!(merge_json_files(dir.path()).unwrap(), None);
}

#[test]
fn the_artifact_lands_in_a_folder_named_after_the_run() {
    let mut request = request(None, &[]);
    request.download_root = PathBuf::from("root");
    assert_eq!(
        artifact_dir(&request, RUN_ID),
        PathBuf::from("root").join("workflow-run-4242")
    );
}

#[test]
fn find_poll_interval_caps_at_five_seconds() {
    for (input, expected) in [(20, 5), (2, 2), (5, 5), (0, 0)] {
        assert_eq!(
            find_poll_interval(Duration::from_secs(input)),
            Duration::from_secs(expected)
        );
    }
}

#[test]
fn run_not_found_message_reports_the_search_without_duplicating_not_found() {
    let since = DateTime::parse_from_rfc3339("2026-01-02T03:04:05Z")
        .unwrap()
        .with_timezone(&Utc);
    let seen = run_not_found_message(
        &request(Some(BRANCH), &[]),
        since,
        3,
        Some("2026-01-02T03:00:00Z"),
    );
    for expected in [
        WORKFLOW,
        BRANCH,
        "since=2026-01-02T03:04:05Z",
        "seen_count=3",
        "latest_created_at=2026-01-02T03:00:00Z",
    ] {
        assert!(seen.contains(expected), "{seen}");
    }
    let empty = run_not_found_message(&request(None, &[]), since, 0, None);
    assert!(empty.contains("ref=main") && empty.contains("latest_created_at=none"));
    let text = IntegrationError::not_found(empty).to_string();
    assert_eq!(text.matches("not found").count(), 1, "{text}");
}

const SHA: &str = "0123456789abcdef0123456789abcdef01234567";
const ARTIFACT: &str = "report";

fn candidate(database_id: u64, status: &str, conclusion: &str) -> WorkflowRunCandidate {
    WorkflowRunCandidate {
        database_id,
        workflow_name: WORKFLOW.to_string(),
        status: status.to_string().into(),
        conclusion: conclusion.to_string().into(),
        head_sha: SHA.to_string(),
        url: String::new(),
        created_at: String::new(),
    }
}

#[test]
fn an_unknown_run_status_keeps_its_text() {
    let run: WorkflowRunCandidate =
        serde_json::from_str(r#"{"databaseId":1,"status":"on_hold"}"#).unwrap();
    assert_eq!(run.status, WorkflowStatus::Unknown("on_hold".to_string()));
    assert_eq!(run.status.to_string(), "on_hold");
    assert_eq!(run.conclusion.to_string(), "");
}

#[test]
fn reuse_needs_an_artifact_and_no_input() {
    let mut with_artifact = request(None, &[]);
    with_artifact.artifact = Some(ARTIFACT.to_string());
    assert!(reuse_allowed(&with_artifact));
    assert!(!reuse_allowed(&request(None, &[])));
    let mut with_input = request(None, &["suite=smoke"]);
    with_input.artifact = Some(ARTIFACT.to_string());
    assert!(!reuse_allowed(&with_input));
}

#[test]
fn only_completed_successes_are_reusable_newest_first() {
    let runs = [
        candidate(1, "completed", "failure"),
        candidate(2, "completed", "success"),
        candidate(5, "completed", "cancelled"),
        candidate(3, "completed", "failure"),
        candidate(4, "completed", "success"),
        candidate(6, "in_progress", ""),
    ];
    let order: Vec<u64> = reusable_candidates(&runs)
        .iter()
        .map(|run| run.database_id)
        .collect();
    assert_eq!(order, [4, 2]);
}

#[test]
fn the_newest_unfinished_run_is_the_one_to_attach_to() {
    let runs = [
        candidate(1, "completed", "success"),
        candidate(2, "queued", ""),
        candidate(3, "in_progress", ""),
    ];
    assert_eq!(active_candidate(&runs).map(|run| run.database_id), Some(3));
    assert_eq!(active_candidate(&runs[..1]), None);
}

#[test]
fn the_commit_lookups_use_the_ref_the_sha_and_the_repo() {
    let mut repo_request = request(Some(BRANCH), &[]);
    repo_request.repo = Some("o/r".to_string());
    assert_eq!(
        sha_args(&repo_request),
        ["api", "repos/o/r/commits/feat/GH-7", "--jq", ".sha"]
    );
    let list = commit_list_args(SHA).join(" ");
    assert!(list.contains(&format!("--commit {SHA}")));
    assert!(!list.contains("--workflow"));
    assert_eq!(
        artifact_names_args(&request(None, &[]), RUN_ID)[1],
        "repos/{owner}/{repo}/actions/runs/4242/artifacts"
    );
}

/// Downloads like `gh run download`, which refuses to write over an existing file.
fn no_overwrite_download(file: PathBuf) -> ScriptedRunner {
    ScriptedRunner::new().answering(move |_| {
        let taken = file.exists();
        if !taken {
            fs::write(&file, r#"{"tests":7}"#)?;
        }
        Ok(ScriptedOutput {
            status_code: i32::from(taken),
            ..ScriptedOutput::default()
        })
    })
}

#[test]
fn a_report_already_downloaded_is_read_again() {
    let root = TempDir::new().unwrap();
    let mut request = request(None, &[]);
    request.artifact = Some(ARTIFACT.to_string());
    request.download_root = root.path().to_path_buf();
    let file = artifact_dir(&request, RUN_ID).join("result.json");
    let runner = no_overwrite_download(file).runner();
    let read = || {
        fetch_report(
            &request,
            RUN_ID,
            String::new(),
            WorkflowConclusion::Success,
            SHA.to_string(),
        )
        .unwrap()
        .artifact
    };
    let (first, second) = with_runner(runner, || (read(), read()));
    assert_eq!(first, Some(json!({"tests": 7})));
    assert_eq!(second, first);
}
