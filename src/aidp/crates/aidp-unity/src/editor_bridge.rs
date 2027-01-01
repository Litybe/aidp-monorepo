//! Test run through the file bridge of the open editor: request, poll, flaky reruns, report.

use crate::bridge_file::{request_and_wait, unique_id};
use crate::error::UnityError;
use crate::models::constants::bridge::*;
use crate::models::enums::TestPlatform;
use crate::models::{BridgeRequest, BridgeTestResult, PlatformReport, TestCounts, TestRunRequest};
use crate::triage::triage;
use aidp_util::join_parts::join_parts;
use std::collections::HashSet;
use std::path::Path;
use std::time::{Duration, Instant};

fn file_name(id: &str, platform: TestPlatform) -> String {
    format!("{id}-{}.{JSON_EXTENSION}", platform.as_str())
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
    let results = join_parts(project, &TEST_RESULTS_DIR);
    let body = serde_json::to_string(&BridgeRequest {
        filter: (!filter.is_empty()).then(|| filter.to_vec()),
    })?;
    let answer = request_and_wait::<BridgeTestResult>(
        &results
            .join(TEST_REQUESTS_DIR)
            .join(file_name(&id, platform)),
        &results.join(file_name(&id, platform)),
        &body,
        Duration::from_secs(timeout_seconds),
        poll,
        &std::thread::sleep,
        &mut || false,
    )?;
    let Some(result) = answer else {
        return Err(UnityError::Timeout {
            seconds: timeout_seconds,
        });
    };
    match result.error {
        Some(message) if !message.is_empty() => Err(UnityError::Bridge { message }),
        _ => Ok(result),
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
        TestCounts {
            total: first.total,
            passed: first.passed,
            skipped: first.skipped,
        },
        outcome,
        started.elapsed().as_secs(),
    ))
}

#[cfg(test)]
#[path = "../tests/unit/editor_bridge_tests.rs"]
mod tests;
