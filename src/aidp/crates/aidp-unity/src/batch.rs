//! Test run through `Unity.exe -batchmode`: arguments, exit codes, flaky reruns and the report.

use crate::ci_runs::progress_file;
use crate::error::UnityError;
use crate::models::constants::batch::*;
use crate::models::enums::TestPlatform;
use crate::models::{PlatformReport, TestCounts, TestRunRequest};
use crate::nunit::parse_nunit;
use crate::process::run_with_timeout;
use crate::triage::triage;
use aidp_util::env::TEST_PROGRESS_ENV;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

/// The `-testFilter` value: each name anchored, regex-escaped, `;` read as any character, names
/// joined by `;`.
pub fn filter_argument(names: &[String]) -> String {
    names
        .iter()
        .map(|name| {
            let escaped = regex::escape(name).replace(FILTER_SEPARATOR, FILTER_ANY_CHARACTER);
            format!("{FILTER_START}{escaped}{FILTER_END}")
        })
        .collect::<Vec<_>>()
        .join(FILTER_SEPARATOR)
}

/// The Unity command line; `-nographics` only for EditMode.
pub fn build_args(
    project: &Path,
    platform: TestPlatform,
    results: &Path,
    log: &Path,
    filter: &[String],
) -> Vec<String> {
    let mut args = vec![FLAG_BATCH_MODE.to_string(), FLAG_NO_BURST.to_string()];
    if platform == TestPlatform::EditMode {
        args.push(FLAG_NO_GRAPHICS.to_string());
    }
    args.extend([
        FLAG_PROJECT_PATH.to_string(),
        project.to_string_lossy().into_owned(),
        FLAG_RUN_TESTS.to_string(),
        FLAG_TEST_PLATFORM.to_string(),
        platform.as_str().to_string(),
        FLAG_TEST_RESULTS.to_string(),
        results.to_string_lossy().into_owned(),
        FLAG_LOG_FILE.to_string(),
        log.to_string_lossy().into_owned(),
    ]);
    if !filter.is_empty() {
        args.push(FLAG_TEST_FILTER.to_string());
        args.push(filter_argument(filter));
    }
    args
}

/// `Ok(true)` for exit 0, `Ok(false)` for exit 2 (tests failed), any other code is an infra error.
pub fn check_exit(code: i32) -> Result<bool, UnityError> {
    match code {
        EXIT_OK => Ok(true),
        EXIT_TESTS_FAILED => Ok(false),
        other => Err(UnityError::UnexpectedExit { code: other }),
    }
}

fn artifact_path(out_dir: &Path, platform: TestPlatform, suffix: &str, extension: &str) -> PathBuf {
    out_dir.join(format!("{}{}.{extension}", platform.as_str(), suffix))
}

fn run_once(
    request: &TestRunRequest,
    platform: TestPlatform,
    filter: &[String],
    suffix: &str,
) -> Result<crate::models::NunitReport, UnityError> {
    std::fs::create_dir_all(&request.out_dir)?;
    let results = artifact_path(&request.out_dir, platform, suffix, XML_EXTENSION);
    let log = artifact_path(&request.out_dir, platform, suffix, LOG_EXTENSION);
    let editor = request
        .editor
        .clone()
        .unwrap_or_else(|| PathBuf::from(DEFAULT_EDITOR));
    let args = build_args(&request.project, platform, &results, &log, filter);
    let mut command = Command::new(editor);
    command.args(args);
    if let Some(dir) = &request.progress_dir {
        command.env(TEST_PROGRESS_ENV, progress_file(dir, platform));
    }
    let code = run_with_timeout(&mut command, request.timeout_seconds)?;
    check_exit(code)?;
    let xml = std::fs::read_to_string(&results).map_err(|error| unread_result(results, &error))?;
    Ok(parse_nunit(&xml))
}

/// Only an absent result file is missing; any other failure keeps its cause.
fn unread_result(path: PathBuf, error: &std::io::Error) -> UnityError {
    if error.kind() == std::io::ErrorKind::NotFound {
        UnityError::MissingResult { path }
    } else {
        UnityError::Unreadable {
            path,
            reason: error.to_string(),
        }
    }
}

/// Runs one platform, reruns the few failures by name, and builds its report.
pub fn run_batch(
    request: &TestRunRequest,
    platform: TestPlatform,
    known: &HashSet<String>,
) -> Result<PlatformReport, UnityError> {
    let started = Instant::now();
    let first = run_once(request, platform, &request.filter, "")?;
    let mut attempt = 0;
    let outcome = triage(&first.failed, known, request.max_flaky_reruns, |names| {
        attempt += 1;
        let suffix = format!("{RERUN_SUFFIX}{attempt}");
        run_once(request, platform, names, &suffix).map(|rerun| rerun.failed)
    })?;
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
#[path = "../tests/unit/batch_tests.rs"]
mod tests;
