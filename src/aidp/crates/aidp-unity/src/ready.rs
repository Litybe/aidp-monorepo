//! Makes the editor ready for a test run: right branch, editor open and idle, compile gate green.

use crate::bridge_file::{read_json, request_and_wait, unique_id};
use crate::checkout::{checkout_branch, fast_forward, is_editor_noise};
use crate::error::UnityError;
use crate::git::git;
use crate::models::constants::batch::{DEFAULT_EDITOR, FLAG_PROJECT_PATH};
use crate::models::constants::bridge::EMPTY_REQUEST_BODY;
use crate::models::constants::ready::*;
use crate::models::enums::{CheckoutRule, HeartbeatState, ReadyBlock};
use crate::refresh::{request_file, result_file};
use crate::{
    models::{CompileResult, Heartbeat},
    UnityReadyReport, UnityReadyRequest,
};
use aidp_core::git::unstaged_non_eol_changes;
use aidp_core::models::constants::git::{CHECKOUT, FETCH, ORIGIN_REMOTE, PATH_SEPARATOR_ARG};
use aidp_core::tool_client::ToolClient;
use aidp_core::{models::process::ProcessSpec, process_runner::ProcessRunner};
use aidp_util::join_parts::join_parts;
use aidp_util::names::GIT_DIR;
use chrono::{DateTime, Utc};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// True when the heartbeat is newer than `max(staleAfterSeconds * 2, stale_seconds)` and carries a state
/// other than the one a closing editor writes last.
pub fn heartbeat_is_fresh(heartbeat: &Heartbeat, now: DateTime<Utc>, stale_seconds: i64) -> bool {
    let has_state = match &heartbeat.state {
        Some(HeartbeatState::Idle) => true,
        Some(HeartbeatState::Other(state)) => !state.is_empty(),
        Some(HeartbeatState::Quitting) | None => false,
    };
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

/// The editor's last heartbeat, `None` when it is absent, unreadable or still being written.
pub(crate) fn read_heartbeat(project: &Path) -> Option<Heartbeat> {
    read_json(&join_parts(project, &HEARTBEAT_FILE))
}

fn blocked(mut report: UnityReadyReport, reason: ReadyBlock, message: String) -> UnityReadyReport {
    report.ok = false;
    report.blocked = Some(reason);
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
                    return Ok(blocked(report, ReadyBlock::GitFailed, error.to_string()));
                }
            }
        }
    }
    let poll = Duration::from_millis(request.poll_millis);
    if !heartbeat_is_fresh(
        &read_heartbeat(&request.project).unwrap_or_default(),
        Utc::now(),
        request.stale_seconds,
    ) {
        if !request.open_if_closed {
            return Ok(blocked(
                report,
                ReadyBlock::EditorClosed,
                format!("no fresh editor heartbeat in {}", request.project.display()),
            ));
        }
        if let Err(error) = spawn_editor(runner, request) {
            return Ok(blocked(
                report,
                ReadyBlock::EditorOpenFailed,
                error.to_string(),
            ));
        }
        report.opened = true;
        if !wait_idle(request, poll, pause) {
            return Ok(blocked(
                report,
                ReadyBlock::EditorTimeout,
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
            ReadyBlock::CompileFailed,
            MESSAGE_COMPILE_FAILED.to_string(),
        ))
    }
}

fn discard_editor_noise(runner: &dyn ProcessRunner, project: &Path) -> Result<(), UnityError> {
    let listed = git(runner, project, &GIT_DIFF_NAMES)?;
    let changed = unstaged_non_eol_changes(&ToolClient::git(runner, project)).ok();
    for path in listed.split(NUL_SEPARATOR).filter(|path| !path.is_empty()) {
        let noise = is_editor_noise(path, CheckoutRule::Ready)
            || changed
                .as_ref()
                .is_some_and(|changed| !changed.contains(path));
        if !noise {
            continue;
        }
        git(runner, project, &[CHECKOUT, PATH_SEPARATOR_ARG, path])?;
    }
    Ok(())
}

fn sync_branch(
    runner: &dyn ProcessRunner,
    project: &Path,
    branch: &str,
) -> Result<(String, bool), UnityError> {
    git(runner, project, &[FETCH, ORIGIN_REMOTE, branch])?;
    let remote = format!("{GIT_REMOTE_PREFIX}{branch}");
    let before = git(runner, project, &GIT_REV_PARSE)?;
    let target = git(runner, project, &[GIT_VERIFY[0], GIT_VERIFY[1], &remote])?;
    let current = git(runner, project, &["branch", "--show-current"])?;
    if current != branch || before != target {
        discard_editor_noise(runner, project)?;
        if current != branch {
            checkout_branch(runner, project, branch, CheckoutRule::Ready)?;
        }
        fast_forward(runner, project, branch)?;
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
        let heartbeat = read_heartbeat(&request.project).unwrap_or_default();
        let idle = heartbeat.state == Some(HeartbeatState::Idle);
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
    let answer = request_and_wait::<CompileResult>(
        &request_file(project, &id),
        &result_file(project, &id),
        EMPTY_REQUEST_BODY,
        Duration::from_secs(timeout_seconds),
        poll,
        pause,
        &mut || false,
    )?;
    Ok(answer.is_some_and(|result| result.ok))
}

#[cfg(test)]
#[path = "../tests/unit/ready_tests.rs"]
mod tests;
