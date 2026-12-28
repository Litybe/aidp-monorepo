//! Entry point of a test run: known failures, every platform, one report file each.

use crate::batch::run_batch;
use crate::editor_bridge::run_editor;
use crate::error::UnityError;
use crate::known_failures::read_known_failures;
use crate::models::constants::report::NO_TEST_RAN;
use crate::models::enums::{TestMode, TestPlatform};
use crate::models::{PlatformReport, TestRunRequest, TestRunSummary};
use crate::report_file::write_report;
use std::collections::HashSet;
use std::time::Instant;

/// Runs the requested platforms in order. A platform whose run cannot produce a result gets a
/// report with `infra_error`, and so does a run without any test; only an unwritable output folder is an `Err`.
pub fn run_tests(request: &TestRunRequest) -> Result<TestRunSummary, UnityError> {
    let known = match &request.known_failures {
        Some(path) => read_known_failures(path)?,
        None => HashSet::new(),
    };
    let mut reports = Vec::new();
    for platform in request.platform.expand() {
        let started = Instant::now();
        let report = match run_platform(request, platform, &known) {
            Ok(report) => report,
            Err(error) => {
                PlatformReport::infra(platform, error.to_string(), started.elapsed().as_secs())
            }
        };
        write_report(&request.out_dir, &report)?;
        reports.push(report);
    }
    if reports.iter().all(|report| report.ok && report.total == 0) {
        for (report, platform) in reports.iter_mut().zip(request.platform.expand()) {
            *report = PlatformReport::infra(platform, NO_TEST_RAN.to_string(), report.seconds);
            write_report(&request.out_dir, report)?;
        }
    }
    Ok(TestRunSummary {
        ok: reports.iter().all(|report| report.ok),
        reports,
    })
}

fn run_platform(
    request: &TestRunRequest,
    platform: TestPlatform,
    known: &HashSet<String>,
) -> Result<PlatformReport, UnityError> {
    match request.mode {
        TestMode::Batch => run_batch(request, platform, known),
        TestMode::Editor => run_editor(request, platform, known),
    }
}

#[cfg(test)]
#[path = "../tests/unit/runner_tests.rs"]
mod tests;
