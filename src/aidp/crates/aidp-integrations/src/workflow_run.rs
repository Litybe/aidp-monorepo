//! Dispatches a GitHub Actions workflow, waits for its run and fetches its artifact, through `gh`.

use crate::gh::gh;
use crate::models::constants::workflow_run::*;
use crate::models::workflow_run_listing::WorkflowRunListing;
use crate::models::workflow_run_report::WorkflowRunReport;
use crate::models::workflow_run_request::WorkflowRunRequest;
use crate::models::workflow_run_view::WorkflowRunView;
use crate::IntegrationError;
use chrono::{DateTime, Duration as SkewDuration, SecondsFormat, Utc};
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

#[cfg(test)]
#[path = "../tests/unit/workflow_run_tests.rs"]
mod tests;

fn upstream(error: anyhow::Error) -> IntegrationError {
    IntegrationError::Upstream(error.to_string())
}

/// `KEY=VALUE` inputs of a request, each checked to carry a key.
pub fn validate_inputs(inputs: &[String]) -> Result<(), IntegrationError> {
    for input in inputs {
        let has_key = input
            .split_once(INPUT_SEPARATOR)
            .is_some_and(|(key, _)| !key.trim().is_empty());
        if !has_key {
            return Err(IntegrationError::Conflict(format!("{BAD_INPUT} `{input}`")));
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
        FLAG_REF.to_string(),
        git_ref.to_string(),
    ];
    for input in &request.inputs {
        args.push(FLAG_FIELD.to_string());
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
        FLAG_WORKFLOW,
        request.workflow.as_str(),
        FLAG_BRANCH,
        git_ref,
        FLAG_EVENT,
        EVENT_DISPATCH,
        FLAG_LIMIT,
        LIST_LIMIT,
        FLAG_JSON,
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
                    .is_some_and(|extension| extension == JSON_EXTENSION)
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
            IntegrationError::Upstream(format!("{BAD_ARTIFACT_JSON} {}: {error}", file.display()))
        })?;
        match value {
            Value::Object(object) => merged.extend(object),
            other => {
                let stem = file
                    .file_stem()
                    .map(|stem| stem.to_string_lossy().to_string())
                    .unwrap_or_default();
                merged.insert(stem, other);
            }
        }
    }
    Ok(Some(Value::Object(merged)))
}

fn gh_strings(args: &[String], repo: Option<&str>) -> Result<String, IntegrationError> {
    let borrowed: Vec<&str> = args.iter().map(String::as_str).collect();
    gh(&borrowed, repo).map_err(upstream)
}

/// The sleep between two `gh run list` calls, capped at `FIND_POLL_SECONDS`.
pub fn find_poll_interval(poll_interval: Duration) -> Duration {
    poll_interval.min(Duration::from_secs(FIND_POLL_SECONDS))
}

/// The not-found detail: workflow, ref, cutoff and what the last listing showed.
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
            .map_err(|error| IntegrationError::Upstream(error.to_string()))?;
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
            return Err(IntegrationError::NotFound(run_not_found_message(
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
        COMMAND_VIEW,
        id.as_str(),
        FLAG_JSON,
        VIEW_FIELDS,
    ]
    .map(str::to_string);
    loop {
        let text = gh_strings(&args, request.repo.as_deref())?;
        let view: WorkflowRunView = serde_json::from_str(&text)
            .map_err(|error| IntegrationError::Upstream(error.to_string()))?;
        if view.status == STATUS_COMPLETED {
            return Ok(view);
        }
        if Instant::now() >= deadline {
            return Err(IntegrationError::Upstream(format!(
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

/// Dispatches the workflow, waits for its run to complete and downloads the artifact.
/// A run that ends in failure is a report with `passed: false`, not an error.
pub fn workflow_run(request: &WorkflowRunRequest) -> Result<WorkflowRunReport, IntegrationError> {
    validate_inputs(&request.inputs)?;
    let deadline = Instant::now() + request.timeout;
    let since = Utc::now() - SkewDuration::seconds(CLOCK_SKEW_SECONDS);
    gh_strings(&dispatch_args(request), request.repo.as_deref())?;
    let find_deadline = Instant::now()
        + request
            .timeout
            .min(Duration::from_secs(FIND_TIMEOUT_SECONDS));
    let run_id = find_run(request, since, find_deadline)?;
    let view = await_run(request, run_id, deadline)?;
    let conclusion = view.conclusion.unwrap_or_default();
    let mut report = WorkflowRunReport {
        run_id,
        url: view.url,
        passed: conclusion == CONCLUSION_SUCCESS,
        conclusion,
        head_sha: view.head_sha,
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
        gh_strings(&args, request.repo.as_deref())?;
        report.artifact = merge_json_files(&dir)?;
        report.artifact_dir = Some(dir_text);
    }
    Ok(report)
}
