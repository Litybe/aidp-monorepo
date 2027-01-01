//! Dispatches a GitHub Actions workflow, waits for its run and fetches its artifact, through `gh`.

use crate::gh::gh;
use crate::models::constants::gh_args::{
    API_COMMAND, BRANCH_FLAG, JQ_FLAG, JSON_FLAG, REF_FLAG, REPOS_SEGMENT, STRING_FIELD_FLAG,
    VIEW_COMMAND, WORKFLOW_FLAG,
};
use crate::models::constants::workflow_run::*;
use crate::models::enums::workflow_conclusion::WorkflowConclusion;
use crate::models::enums::workflow_status::WorkflowStatus;
use crate::models::workflow_run_candidate::WorkflowRunCandidate;
use crate::models::workflow_run_listing::WorkflowRunListing;
use crate::models::workflow_run_report::WorkflowRunReport;
use crate::models::workflow_run_request::WorkflowRunRequest;
use crate::models::workflow_run_view::WorkflowRunView;
use crate::IntegrationError;
use aidp_util::paths::file_stem_string;
use chrono::{DateTime, Duration as SkewDuration, SecondsFormat, Utc};
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

#[cfg(test)]
#[path = "../tests/unit/workflow_run_tests.rs"]
mod tests;

/// `KEY=VALUE` inputs of a request, each checked to carry a key.
pub fn validate_inputs(inputs: &[String]) -> Result<(), IntegrationError> {
    for input in inputs {
        let has_key = input
            .split_once(INPUT_SEPARATOR)
            .is_some_and(|(key, _)| !key.trim().is_empty());
        if !has_key {
            return Err(IntegrationError::conflict(format!("{BAD_INPUT} `{input}`")));
        }
    }
    Ok(())
}

/// The `gh workflow run` arguments: the workflow, its ref and one `-f` per input.
pub fn dispatch_args(request: &WorkflowRunRequest) -> Vec<String> {
    let git_ref = request.git_ref.as_deref().unwrap_or(DEFAULT_REF);
    let mut args = vec![
        COMMAND_WORKFLOW.to_string(),
        COMMAND_RUN.to_string(),
        request.workflow.clone(),
        REF_FLAG.to_string(),
        git_ref.to_string(),
    ];
    for input in &request.inputs {
        args.push(STRING_FIELD_FLAG.to_string());
        args.push(input.clone());
    }
    args
}

/// The `gh run list` arguments finding the runs a dispatch of the request created.
pub fn list_args(request: &WorkflowRunRequest) -> Vec<String> {
    let git_ref = request.git_ref.as_deref().unwrap_or(DEFAULT_REF);
    [
        COMMAND_RUN,
        COMMAND_LIST,
        WORKFLOW_FLAG,
        request.workflow.as_str(),
        BRANCH_FLAG,
        git_ref,
        FLAG_EVENT,
        EVENT_DISPATCH,
        FLAG_LIMIT,
        LIST_LIMIT,
        JSON_FLAG,
        LIST_FIELDS,
    ]
    .map(str::to_string)
    .to_vec()
}

/// The newest run created at or after `since`.
pub fn newest_run_since(
    listings: &[WorkflowRunListing],
    since: DateTime<Utc>,
) -> Option<&WorkflowRunListing> {
    listings
        .iter()
        .filter(|listing| {
            DateTime::parse_from_rfc3339(&listing.created_at)
                .is_ok_and(|created| created.with_timezone(&Utc) >= since)
        })
        .max_by_key(|listing| listing.database_id)
}

/// Every `.json` file under `dir`, merged: objects are merged key by key (later files win),
/// any other value sits under its file name.
pub fn merge_json_files(dir: &Path) -> Result<Option<Value>, IntegrationError> {
    let mut files: Vec<PathBuf> = walkdir::WalkDir::new(dir)
        .into_iter()
        .flatten()
        .map(walkdir::DirEntry::into_path)
        .filter(|path| {
            path.is_file()
                && path
                    .extension()
                    .is_some_and(|extension| extension == "json")
        })
        .collect();
    files.sort();
    if files.is_empty() {
        return Ok(None);
    }
    let mut merged = Map::new();
    for file in files {
        let text = std::fs::read_to_string(&file)?;
        let value: Value = serde_json::from_str(&text).map_err(|error| {
            IntegrationError::upstream(format!("{BAD_ARTIFACT_JSON} {}: {error}", file.display()))
        })?;
        match value {
            Value::Object(object) => merged.extend(object),
            other => {
                let stem = file_stem_string(&file);
                merged.insert(stem, other);
            }
        }
    }
    Ok(Some(Value::Object(merged)))
}

fn gh_strings(args: &[String], repo: Option<&str>) -> Result<String, IntegrationError> {
    let borrowed: Vec<&str> = args.iter().map(String::as_str).collect();
    gh(&borrowed, repo).map_err(IntegrationError::upstream_from)
}

/// The sleep between two `gh run list` calls, capped at `FIND_POLL_SECONDS`.
pub fn find_poll_interval(poll_interval: Duration) -> Duration {
    poll_interval.min(Duration::from_secs(FIND_POLL_SECONDS))
}

/// The not-found detail: workflow, ref, cutoff and what the last listing showed.
#[expect(
    clippy::disallowed_methods,
    reason = "a GitHub search bound and its message, in whole seconds"
)]
pub fn run_not_found_message(
    request: &WorkflowRunRequest,
    since: DateTime<Utc>,
    seen_count: usize,
    latest_created_at: Option<&str>,
) -> String {
    let git_ref = request.git_ref.as_deref().unwrap_or(DEFAULT_REF);
    format!(
        "{RUN_NOT_FOUND} (workflow={}, ref={git_ref}, since={}, seen_count={seen_count}, latest_created_at={})",
        request.workflow,
        since.to_rfc3339_opts(SecondsFormat::Secs, true),
        latest_created_at.unwrap_or(NO_RUN_SEEN)
    )
}

fn find_run(
    request: &WorkflowRunRequest,
    since: DateTime<Utc>,
    deadline: Instant,
) -> Result<u64, IntegrationError> {
    let args = list_args(request);
    loop {
        let text = gh_strings(&args, request.repo.as_deref())?;
        let listings: Vec<WorkflowRunListing> = serde_json::from_str(&text)
            .map_err(|error| IntegrationError::upstream(error.to_string()))?;
        if let Some(found) = newest_run_since(&listings, since) {
            return Ok(found.database_id);
        }
        if Instant::now() >= deadline {
            let latest_created_at = listings
                .iter()
                .filter_map(|listing| {
                    DateTime::parse_from_rfc3339(&listing.created_at)
                        .ok()
                        .map(|created| (created, listing.created_at.as_str()))
                })
                .max_by_key(|(created, _)| *created)
                .map(|(_, raw)| raw);
            return Err(IntegrationError::not_found(run_not_found_message(
                request,
                since,
                listings.len(),
                latest_created_at,
            )));
        }
        std::thread::sleep(find_poll_interval(request.poll_interval));
    }
}

fn await_run(
    request: &WorkflowRunRequest,
    run_id: u64,
    deadline: Instant,
) -> Result<WorkflowRunView, IntegrationError> {
    let id = run_id.to_string();
    let args = [
        COMMAND_RUN,
        VIEW_COMMAND,
        id.as_str(),
        JSON_FLAG,
        VIEW_FIELDS,
    ]
    .map(str::to_string);
    loop {
        let text = gh_strings(&args, request.repo.as_deref())?;
        let view: WorkflowRunView = serde_json::from_str(&text)
            .map_err(|error| IntegrationError::upstream(error.to_string()))?;
        if view.status == WorkflowStatus::Completed {
            return Ok(view);
        }
        if Instant::now() >= deadline {
            return Err(IntegrationError::upstream(format!(
                "{RUN_TIMEOUT} (run {run_id})"
            )));
        }
        std::thread::sleep(request.poll_interval);
    }
}

/// Where the artifact of run `run_id` lands under the request's download root.
pub fn artifact_dir(request: &WorkflowRunRequest, run_id: u64) -> PathBuf {
    request
        .download_root
        .join(format!("{ARTIFACT_DIR_PREFIX}{run_id}"))
}

/// The `gh api` arguments reading the full SHA a ref points to.
pub fn sha_args(request: &WorkflowRunRequest) -> Vec<String> {
    let git_ref = request.git_ref.as_deref().unwrap_or(DEFAULT_REF);
    let repo = request.repo.as_deref().unwrap_or(CURRENT_REPO);
    [
        API_COMMAND.to_string(),
        format!("{REPOS_SEGMENT}/{repo}/{API_COMMITS}/{git_ref}"),
        JQ_FLAG.to_string(),
        SHA_QUERY.to_string(),
    ]
    .to_vec()
}

/// The `gh run list` arguments listing the runs of every workflow on one commit.
pub fn commit_list_args(sha: &str) -> Vec<String> {
    [
        COMMAND_RUN,
        COMMAND_LIST,
        FLAG_COMMIT,
        sha,
        FLAG_LIMIT,
        LIST_LIMIT,
        JSON_FLAG,
        COMMIT_LIST_FIELDS,
    ]
    .map(str::to_string)
    .to_vec()
}

/// The `gh api` arguments listing the names of the unexpired artifacts of a run.
pub fn artifact_names_args(request: &WorkflowRunRequest, run_id: u64) -> Vec<String> {
    let repo = request.repo.as_deref().unwrap_or(CURRENT_REPO);
    [
        API_COMMAND.to_string(),
        format!("{REPOS_SEGMENT}/{repo}/{API_RUNS}/{run_id}/{API_ARTIFACTS}"),
        JQ_FLAG.to_string(),
        ARTIFACT_NAMES_QUERY.to_string(),
    ]
    .to_vec()
}

/// True when a request may reuse an earlier run: it names an artifact and has no input.
pub fn reuse_allowed(request: &WorkflowRunRequest) -> bool {
    request.inputs.is_empty() && request.artifact.is_some()
}

/// Successful completed runs of any workflow on the commit, newest first.
pub fn reusable_candidates(runs: &[WorkflowRunCandidate]) -> Vec<&WorkflowRunCandidate> {
    let mut ordered: Vec<&WorkflowRunCandidate> = runs
        .iter()
        .filter(|run| {
            run.status == WorkflowStatus::Completed && run.conclusion == WorkflowConclusion::Success
        })
        .collect();
    ordered.sort_by_key(|run| std::cmp::Reverse(run.database_id));
    ordered
}

/// The newest run still queued or running.
pub fn active_candidate(runs: &[WorkflowRunCandidate]) -> Option<&WorkflowRunCandidate> {
    runs.iter()
        .filter(|run| {
            matches!(
                run.status,
                WorkflowStatus::Queued
                    | WorkflowStatus::InProgress
                    | WorkflowStatus::Waiting
                    | WorkflowStatus::Pending
                    | WorkflowStatus::Requested
            )
        })
        .max_by_key(|run| run.database_id)
}

fn commit_runs(request: &WorkflowRunRequest) -> Option<Vec<WorkflowRunCandidate>> {
    let sha = gh_strings(&sha_args(request), None).ok()?;
    let sha = sha.trim();
    if sha.len() != SHA_LENGTH {
        return None;
    }
    let text = gh_strings(&commit_list_args(sha), request.repo.as_deref()).ok()?;
    serde_json::from_str(&text).ok()
}

fn has_artifact(request: &WorkflowRunRequest, run_id: u64, name: &str) -> bool {
    gh_strings(&artifact_names_args(request, run_id), None)
        .is_ok_and(|names| names.lines().any(|line| line.trim() == name))
}

fn reuse_completed(
    request: &WorkflowRunRequest,
    runs: &[WorkflowRunCandidate],
    name: &str,
) -> Option<WorkflowRunReport> {
    let found = reusable_candidates(runs)
        .into_iter()
        .find(|run| has_artifact(request, run.database_id, name))?;
    reusable(fetch_report(
        request,
        found.database_id,
        found.url.clone(),
        found.conclusion.clone(),
        found.head_sha.clone(),
    ))
}

/// The report of a run to reuse; a failed read is logged, and the caller dispatches.
fn reusable(report: Result<WorkflowRunReport, IntegrationError>) -> Option<WorkflowRunReport> {
    report
        .inspect_err(|error| tracing::warn!(%error, "workflow run not reused"))
        .ok()
}

/// A report built from a run of the same commit that already holds the artifact, if any: a
/// completed run, else the active run once it ends. `None` means dispatch.
fn reused_report(request: &WorkflowRunRequest) -> Option<WorkflowRunReport> {
    if !reuse_allowed(request) {
        return None;
    }
    let name = request.artifact.as_deref()?;
    let runs = commit_runs(request)?;
    if let Some(report) = reuse_completed(request, &runs, name) {
        return Some(report);
    }
    let active = active_candidate(&runs)?;
    let view = await_run(
        request,
        active.database_id,
        Instant::now() + request.timeout,
    )
    .ok()?;
    let conclusion = view.conclusion.unwrap_or_default();
    if conclusion == WorkflowConclusion::Success && has_artifact(request, active.database_id, name)
    {
        return reusable(fetch_report(
            request,
            active.database_id,
            view.url,
            conclusion,
            view.head_sha,
        ));
    }
    let runs = commit_runs(request)?;
    reuse_completed(request, &runs, name)
}

fn fetch_report(
    request: &WorkflowRunRequest,
    run_id: u64,
    url: String,
    conclusion: WorkflowConclusion,
    head_sha: String,
) -> Result<WorkflowRunReport, IntegrationError> {
    let mut report = WorkflowRunReport {
        run_id,
        url,
        passed: conclusion == WorkflowConclusion::Success,
        conclusion: conclusion.to_string(),
        head_sha,
        artifact_dir: None,
        artifact: None,
    };
    if let Some(name) = request.artifact.as_deref() {
        let dir = artifact_dir(request, run_id);
        std::fs::create_dir_all(&dir)?;
        let id = run_id.to_string();
        let dir_text = dir.to_string_lossy().to_string();
        let args = [
            COMMAND_RUN,
            COMMAND_DOWNLOAD,
            id.as_str(),
            FLAG_NAME,
            name,
            FLAG_DIR,
            dir_text.as_str(),
        ]
        .map(str::to_string);
        if let Err(error) = gh_strings(&args, request.repo.as_deref()) {
            if std::fs::read_dir(&dir)?.next().is_none() {
                return Err(error);
            }
            std::fs::remove_dir_all(&dir)?;
            std::fs::create_dir_all(&dir)?;
            gh_strings(&args, request.repo.as_deref())?;
        }
        report.artifact = merge_json_files(&dir)?;
        report.artifact_dir = Some(dir_text);
    }
    Ok(report)
}

/// Dispatches the workflow, waits for its run to complete and downloads the artifact.
/// A request with an artifact and no input first reuses a run of the same commit that holds it.
/// A run that ends in failure is a report with `passed: false`, not an error.
pub fn workflow_run(request: &WorkflowRunRequest) -> Result<WorkflowRunReport, IntegrationError> {
    validate_inputs(&request.inputs)?;
    if let Some(report) = reused_report(request) {
        return Ok(report);
    }
    let deadline = Instant::now() + request.timeout;
    let since = Utc::now() - SkewDuration::seconds(CLOCK_SKEW_SECONDS);
    gh_strings(&dispatch_args(request), request.repo.as_deref())?;
    let find_deadline = Instant::now()
        + request
            .timeout
            .min(Duration::from_secs(FIND_TIMEOUT_SECONDS));
    let run_id = find_run(request, since, find_deadline)?;
    let view = await_run(request, run_id, deadline)?;
    fetch_report(
        request,
        run_id,
        view.url,
        view.conclusion.unwrap_or_default(),
        view.head_sha,
    )
}
