//! Makes the editor ready for a test run: right branch, editor open and idle, compile gate green.

use crate::bridge_file::{read_json, unique_id, write_atomic};
use crate::error::UnityError;
use crate::git::{git, git_succeeds};
use crate::models::constants::batch::DEFAULT_EDITOR;
use crate::models::constants::bridge::{EMPTY_REQUEST_BODY, JSON_EXTENSION};
use crate::models::constants::ready::*;
use crate::models::{CompileResult, Heartbeat, UnityReadyReport, UnityReadyRequest};
use aidp_core::process_runner::{ProcessRunner, ProcessSpec};
use chrono::{DateTime, Utc};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// True when the heartbeat is newer than `max(staleAfterSeconds * 2, stale_seconds)` and carries a state
/// other than the one a closing editor writes last.
pub fn heartbeat_is_fresh(heartbeat: &Heartbeat, now: DateTime<Utc>, stale_seconds: i64) -> bool {
    let has_state = heartbeat
        .state
        .as_deref()
        .is_some_and(|state| !state.is_empty() && state != HEARTBEAT_STATE_QUITTING);
    let Some(at) = heartbeat
        .at
        .as_deref()
        .and_then(|text| DateTime::parse_from_rfc3339(text).ok())
    else {
        return false;
    };
    let limit = heartbeat.stale_after_seconds.map_or(stale_seconds, |own| {
        (own * STALE_AFTER_FACTOR).max(stale_seconds)
    });
    has_state && now.signed_duration_since(at).num_seconds() <= limit
}

pub(crate) fn join_parts(project: &Path, parts: &[&str]) -> PathBuf {
    parts
        .iter()
        .fold(project.to_path_buf(), |path, part| path.join(part))
}

pub(crate) fn read_heartbeat(project: &Path) -> Heartbeat {
    read_json(&join_parts(project, &HEARTBEAT_FILE)).unwrap_or_default()
}

fn blocked(mut report: UnityReadyReport, reason: &str, message: String) -> UnityReadyReport {
    report.ok = false;
    report.blocked = Some(reason.to_string());
    report.message = message;
    report
}

/// Brings the checkout to `origin/branch`, opens the editor when closed, refreshes the compile.
/// A blocked step is reported in `blocked`, not as an `Err`.
pub fn ensure_ready(
    runner: &dyn ProcessRunner,
    request: &UnityReadyRequest,
) -> Result<UnityReadyReport, UnityError> {
    ensure_ready_pausing(runner, request, &std::thread::sleep)
}

/// [`ensure_ready`] with `pause` between two looks for the editor's answer.
fn ensure_ready_pausing(
    runner: &dyn ProcessRunner,
    request: &UnityReadyRequest,
    pause: &dyn Fn(Duration),
) -> Result<UnityReadyReport, UnityError> {
    let mut report = UnityReadyReport::default();
    if let Some(branch) = request.branch.as_deref() {
        if request.project.join(GIT_DIR).exists() {
            match sync_branch(runner, &request.project, branch) {
                Ok((head_sha, pulled)) => {
                    report.branch = Some(branch.to_string());
                    report.head_sha = Some(head_sha);
                    report.pulled = pulled;
                }
                Err(error) => {
                    return Ok(blocked(report, BLOCKED_GIT_FAILED, error.to_string()));
                }
            }
        }
    }
    let poll = Duration::from_millis(request.poll_millis);
    if !heartbeat_is_fresh(
        &read_heartbeat(&request.project),
        Utc::now(),
        request.stale_seconds,
    ) {
        if !request.open_if_closed {
            return Ok(blocked(
                report,
                BLOCKED_EDITOR_CLOSED,
                format!("no fresh editor heartbeat in {}", request.project.display()),
            ));
        }
        if let Err(error) = spawn_editor(runner, request) {
            return Ok(blocked(
                report,
                BLOCKED_EDITOR_OPEN_FAILED,
                error.to_string(),
            ));
        }
        report.opened = true;
        if !wait_idle(request, poll, pause) {
            return Ok(blocked(
                report,
                BLOCKED_EDITOR_TIMEOUT,
                format!("editor not idle after {} s", request.timeout_seconds),
            ));
        }
    }
    if refresh_compile(&request.project, request.timeout_seconds, poll, pause)? {
        report.ok = true;
        report.message = MESSAGE_READY.to_string();
        Ok(report)
    } else {
        Ok(blocked(
            report,
            BLOCKED_COMPILE_FAILED,
            MESSAGE_COMPILE_FAILED.to_string(),
        ))
    }
}

fn is_editor_noise(runner: &dyn ProcessRunner, project: &Path, path: &str) -> bool {
    let settings_asset = path.starts_with(NOISE_DIR_PREFIX) && path.ends_with(NOISE_EXTENSION);
    settings_asset || {
        let mut args: Vec<&str> = GIT_DIFF_IGNORE_EOL.to_vec();
        args.extend([GIT_PATH_SEPARATOR, path]);
        git_succeeds(runner, project, &args)
    }
}

fn discard_editor_noise(runner: &dyn ProcessRunner, project: &Path) -> Result<(), UnityError> {
    let listed = git(runner, project, &GIT_DIFF_NAMES)?;
    for path in listed
        .split(NUL_SEPARATOR)
        .filter(|path| !path.is_empty() && is_editor_noise(runner, project, path))
    {
        git(runner, project, &[GIT_CHECKOUT, GIT_PATH_SEPARATOR, path])?;
    }
    Ok(())
}

fn sync_branch(
    runner: &dyn ProcessRunner,
    project: &Path,
    branch: &str,
) -> Result<(String, bool), UnityError> {
    git(runner, project, &[GIT_FETCH[0], GIT_FETCH[1], branch])?;
    let remote = format!("{GIT_REMOTE_PREFIX}{branch}");
    let before = git(runner, project, &GIT_REV_PARSE)?;
    let target = git(runner, project, &[GIT_VERIFY[0], GIT_VERIFY[1], &remote])?;
    let current = git(runner, project, &GIT_SHOW_CURRENT)?;
    if current != branch || before != target {
        discard_editor_noise(runner, project)?;
        if current != branch {
            let local = format!("{GIT_LOCAL_REF_PREFIX}{branch}");
            if git_succeeds(
                runner,
                project,
                &[GIT_VERIFY[0], GIT_VERIFY[1], GIT_QUIET, &local],
            ) {
                git(runner, project, &[GIT_CHECKOUT, branch])?;
            } else {
                git(
                    runner,
                    project,
                    &[GIT_CHECKOUT, GIT_CHECKOUT_NEW, branch, GIT_TRACK, &remote],
                )?;
            }
        }
        git(
            runner,
            project,
            &[GIT_MERGE_FF_ONLY[0], GIT_MERGE_FF_ONLY[1], &remote],
        )?;
    }
    let head = git(runner, project, &GIT_REV_PARSE)?;
    let pulled = head != before;
    Ok((head, pulled))
}

fn spawn_editor(runner: &dyn ProcessRunner, request: &UnityReadyRequest) -> Result<(), UnityError> {
    let editor = request
        .editor
        .clone()
        .unwrap_or_else(|| PathBuf::from(DEFAULT_EDITOR));
    let program = editor.to_string_lossy().into_owned();
    let mut spec = ProcessSpec::new(program.clone())
        .arg(FLAG_PROJECT_PATH)
        .arg(request.project.to_string_lossy());
    spec.exact_program = true;
    spec.pinned_program = true;
    spec.detached = true;
    runner
        .spawn(&spec)
        .map_err(|source| UnityError::Spawn { program, source })?;
    Ok(())
}

fn wait_idle(request: &UnityReadyRequest, poll: Duration, pause: &dyn Fn(Duration)) -> bool {
    let deadline = Instant::now() + Duration::from_secs(request.timeout_seconds);
    loop {
        let heartbeat = read_heartbeat(&request.project);
        let idle = heartbeat.state.as_deref() == Some(HEARTBEAT_STATE_IDLE);
        if idle && heartbeat_is_fresh(&heartbeat, Utc::now(), request.stale_seconds) {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        pause(poll);
    }
}

/// One compile request through the bridge; true when its result says `ok`.
fn refresh_compile(
    project: &Path,
    timeout_seconds: u64,
    poll: Duration,
    pause: &dyn Fn(Duration),
) -> Result<bool, UnityError> {
    let id = unique_id(COMPILE_REQUEST_PREFIX);
    let file = format!("{id}.{JSON_EXTENSION}");
    write_atomic(
        &join_parts(project, &COMPILE_REQUESTS_DIR).join(&file),
        EMPTY_REQUEST_BODY,
    )?;
    let result_path = join_parts(project, &COMPILE_RESULTS_DIR).join(&file);
    let deadline = Instant::now() + Duration::from_secs(timeout_seconds);
    loop {
        if let Some(result) = read_json::<CompileResult>(&result_path) {
            return Ok(result.ok);
        }
        if Instant::now() >= deadline {
            return Ok(false);
        }
        pause(poll);
    }
}

#[cfg(test)]
#[path = "../tests/unit/ready_tests.rs"]
mod tests;
