//! Test run through the file bridge of the open editor: request, poll, flaky reruns, report.

use crate::bridge_file::{read_json, unique_id, write_atomic};
use crate::error::UnityError;
use crate::models::constants::bridge::*;
use crate::models::enums::TestPlatform;
use crate::models::{BridgeRequest, BridgeTestResult, PlatformReport, TestRunRequest};
use crate::triage::triage;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

fn results_dir(project: &Path) -> PathBuf {
    TEST_RESULTS_DIR
        .iter()
        .fold(project.to_path_buf(), |path, part| path.join(part))
}

fn file_name(id: &str, platform: TestPlatform) -> String {
    format!(
        "{id}{ID_MODE_SEPARATOR}{}.{JSON_EXTENSION}",
        platform.as_str()
    )
}

/// Sends one request (empty `filter`: the whole suite) and waits for its result file.
pub fn request_run(
    project: &Path,
    platform: TestPlatform,
    filter: &[String],
    timeout_seconds: u64,
    poll: Duration,
) -> Result<BridgeTestResult, UnityError> {
    let id = unique_id(TEST_REQUEST_PREFIX);
    let results = results_dir(project);
    let body = serde_json::to_string(&BridgeRequest {
        filter: (!filter.is_empty()).then(|| filter.to_vec()),
    })?;
    write_atomic(
        &results
            .join(TEST_REQUESTS_DIR)
            .join(file_name(&id, platform)),
        &body,
    )?;
    let result_path = results.join(file_name(&id, platform));
    let deadline = Instant::now() + Duration::from_secs(timeout_seconds);
    loop {
        if let Some(result) = read_json::<BridgeTestResult>(&result_path) {
            return match result.error {
                Some(message) if !message.is_empty() => Err(UnityError::Bridge { message }),
                _ => Ok(result),
            };
        }
        if Instant::now() >= deadline {
            return Err(UnityError::Timeout {
                seconds: timeout_seconds,
            });
        }
        std::thread::sleep(poll);
    }
}

fn failed_names(result: &BridgeTestResult) -> Vec<String> {
    result
        .failures
        .iter()
        .map(|failure| failure.name.clone())
        .collect()
}

/// Runs one platform in the open editor, reruns the few failures by name, and builds its report.
pub fn run_editor(
    request: &TestRunRequest,
    platform: TestPlatform,
    known: &HashSet<String>,
) -> Result<PlatformReport, UnityError> {
    let started = Instant::now();
    let poll = Duration::from_millis(request.poll_millis);
    let first = request_run(
        &request.project,
        platform,
        &request.filter,
        request.timeout_seconds,
        poll,
    )?;
    let outcome = triage(
        &failed_names(&first),
        known,
        request.max_flaky_reruns,
        |names| {
            request_run(
                &request.project,
                platform,
                names,
                request.timeout_seconds,
                poll,
            )
            .map(|rerun| failed_names(&rerun))
        },
    )?;
    Ok(PlatformReport::completed(
        platform,
        (first.total, first.passed, first.skipped),
        outcome,
        started.elapsed().as_secs(),
    ))
}

#[cfg(test)]
#[path = "../tests/unit/editor_bridge_tests.rs"]
mod tests;
