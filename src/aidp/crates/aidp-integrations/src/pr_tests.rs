//! Reads the CI test run of a pull request, its artifacts and its test rounds, through `gh`.

use crate::gh::{gh, pr_resolve_checked};
use crate::models::constants::gh_args::{BRANCH_FLAG, JSON_FLAG, WORKFLOW_FLAG};
use crate::models::constants::pr_tests::*;
use crate::models::constants::workflow_run::*;
use crate::models::pr_tests_fetch::PrTestsFetch;
use crate::models::workflow_run_candidate::WorkflowRunCandidate;
use crate::models::workflow_run_request::WorkflowRunRequest;
use crate::pr_comments::count_conversation_comments;
use crate::workflow_run::artifact_names_args;
use crate::IntegrationError;
use aidp_util::paths::file_stem_string;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

const HEAD_REF_KEY: &str = "head_ref";
const HEAD_SHA_KEY: &str = "head_sha";
const REPO_KEY: &str = "repo";

fn run_gh(args: &[&str], repo: Option<&str>) -> Result<String, IntegrationError> {
    gh(args, repo).map_err(|error| IntegrationError::upstream(error.to_string()))
}

fn field<'a>(resolved: &'a Value, key: &str) -> Result<&'a str, IntegrationError> {
    resolved
        .get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| IntegrationError::upstream(format!("pull request without {key}")))
}

fn newest_run(
    workflow: &str,
    branch: &str,
    repo: Option<&str>,
) -> Result<Option<WorkflowRunCandidate>, IntegrationError> {
    let text = run_gh(
        &[
            COMMAND_RUN,
            COMMAND_LIST,
            WORKFLOW_FLAG,
            workflow,
            BRANCH_FLAG,
            branch,
            FLAG_LIMIT,
            LIST_LIMIT,
            JSON_FLAG,
            COMMIT_LIST_FIELDS,
        ],
        repo,
    )?;
    let runs: Vec<WorkflowRunCandidate> = serde_json::from_str(&text)
        .map_err(|error| IntegrationError::upstream(error.to_string()))?;
    Ok(runs.into_iter().max_by_key(|run| run.database_id))
}

/// Downloads one artifact into `dir` and reads its files of one extension, by file stem.
fn download(
    run_id: u64,
    artifact: &str,
    extension: &str,
    repo: Option<&str>,
    dir: &Path,
) -> Result<BTreeMap<String, String>, IntegrationError> {
    let target = dir.join(artifact);
    let id = run_id.to_string();
    let target_text = target.to_string_lossy();
    run_gh(
        &[
            COMMAND_RUN,
            COMMAND_DOWNLOAD,
            id.as_str(),
            FLAG_NAME,
            artifact,
            FLAG_DIR,
            &target_text,
        ],
        repo,
    )?;
    let mut files = BTreeMap::new();
    for entry in walkdir::WalkDir::new(&target) {
        let path = entry
            .map_err(|error| IntegrationError::upstream(error.to_string()))?
            .into_path();
        if path.extension().is_some_and(|found| found == extension) {
            let stem = file_stem_string(&path);
            files.insert(stem, std::fs::read_to_string(&path)?);
        }
    }
    Ok(files)
}

fn fetch_artifacts(
    fetch: &mut PrTestsFetch,
    run_id: u64,
    workflow: &str,
    repo: Option<&str>,
) -> Result<(), IntegrationError> {
    let dir = tempfile::tempdir()?;
    let request = WorkflowRunRequest {
        workflow: workflow.to_string(),
        repo: repo.map(str::to_string),
        git_ref: None,
        inputs: Vec::new(),
        artifact: None,
        download_root: dir.path().to_path_buf(),
        timeout: Duration::ZERO,
        poll_interval: Duration::ZERO,
    };
    let args = artifact_names_args(&request, run_id);
    let borrowed: Vec<&str> = args.iter().map(String::as_str).collect();
    let names = run_gh(&borrowed, None)?;
    let listed = |name: &str| names.lines().any(|line| line.trim() == name);
    if listed(REPORTS_ARTIFACT) {
        fetch.reports = download(run_id, REPORTS_ARTIFACT, REPORT_EXTENSION, repo, dir.path())?;
    }
    if listed(LOGS_ARTIFACT) {
        fetch.logs = Some(download(
            run_id,
            LOGS_ARTIFACT,
            LOG_EXTENSION,
            repo,
            dir.path(),
        )?);
    }
    Ok(())
}

/// The newest run of `workflow` on the branch of the PR, with the files of its test artifacts.
pub fn pr_tests(
    number: u64,
    repo: Option<&str>,
    workflow: &str,
) -> Result<PrTestsFetch, IntegrationError> {
    let resolved = pr_resolve_checked(Some(&number.to_string()), repo)?
        .ok_or_else(|| IntegrationError::not_found(NO_PULL_REQUEST))?;
    let slug = field(&resolved, REPO_KEY)?;
    let mut fetch = PrTestsFetch {
        head_sha: field(&resolved, HEAD_SHA_KEY)?.to_string(),
        run: newest_run(workflow, field(&resolved, HEAD_REF_KEY)?, repo)?,
        test_rounds: count_conversation_comments(slug, number, TEST_ROUND_MARKER)?,
        ..PrTestsFetch::default()
    };
    if let Some(run_id) = fetch.run.as_ref().map(|run| run.database_id) {
        fetch_artifacts(&mut fetch, run_id, workflow, repo)?;
    }
    Ok(fetch)
}

#[cfg(test)]
#[path = "../tests/unit/pr_tests_tests.rs"]
mod tests;
