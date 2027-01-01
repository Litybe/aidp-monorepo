//! Local editor sync: clears the Editor noise of the main checkout, then puts it on a ref or back
//! on the base branch and asks the open editor to refresh.

use crate::bridge_file::{request_and_wait, unique_id};
use crate::checkout::{checkout_branch, fast_forward, is_editor_noise};
use crate::error::UnityError;
use crate::git::{git, git_raw};
use crate::models::constants::bridge::EMPTY_REQUEST_BODY;
use crate::models::constants::diff::META_SUFFIX;
use crate::models::constants::heartbeat::HEARTBEAT_STALE_SECONDS;
use crate::models::constants::ready::{GIT_REV_PARSE, NUL_SEPARATOR};
use crate::models::constants::sync::*;
use crate::ready::{heartbeat_is_fresh, read_heartbeat};
use crate::refresh::{request_file, result_file};
use crate::{
    models::enums::{CheckoutRule, RefreshStatus},
    UnitySyncMode,
};
use crate::{
    models::{ChangeClasses, CompileResult},
    EditorRefreshReport, UnitySyncReport, UnitySyncRequest,
};
use aidp_core::models::constants::git::{
    ADD, CHECKOUT, HEAD_REF, MESSAGE_FLAG, ORIGIN_REMOTE, PATH_SEPARATOR_ARG,
};
use aidp_core::process_runner::ProcessRunner;
use chrono::Utc;
use std::collections::HashSet;
use std::path::Path;
use std::time::Duration;

/// Tracked paths modified (staged or not), untracked files left out.
pub fn tracked_changes(
    runner: &dyn ProcessRunner,
    project: &Path,
) -> Result<Vec<String>, UnityError> {
    let raw = git_raw(runner, project, &GIT_STATUS_ARGS)?;
    Ok(aidp_core::git::parse_porcelain_z(&raw)
        .into_iter()
        .map(|entry| entry.path)
        .collect())
}

/// Tracked paths whose content differs from `HEAD` once a carriage return at end of line is ignored.
pub fn non_eol_changes(
    runner: &dyn ProcessRunner,
    project: &Path,
) -> Result<Vec<String>, UnityError> {
    let raw = git_raw(runner, project, &GIT_DIFF_NON_EOL)?;
    Ok(raw
        .split(NUL_SEPARATOR)
        .filter(|path| !path.is_empty())
        .map(str::to_string)
        .collect())
}

/// Sorts the changes: noise to discard (settings, lock, EOL-only), orphan `.meta`, the rest.
pub fn classify_changes(changed: &[String], non_eol_changed: &[String]) -> ChangeClasses {
    let changed_set: HashSet<&str> = changed.iter().map(String::as_str).collect();
    let real: HashSet<&str> = non_eol_changed.iter().map(String::as_str).collect();
    let mut classes = ChangeClasses::default();
    for path in changed {
        let parent_changed = path
            .strip_suffix(META_SUFFIX)
            .map(|parent| changed_set.contains(parent));
        if is_editor_noise(path, CheckoutRule::Sync) || !real.contains(path.as_str()) {
            classes.discard.push(path.clone());
        } else if parent_changed == Some(false) {
            classes.metas.push(path.clone());
        } else {
            classes.other.push(path.clone());
        }
    }
    classes
}

fn with_paths<'a>(head: &[&'a str], paths: &'a [String]) -> Vec<&'a str> {
    let mut args = head.to_vec();
    args.push(PATH_SEPARATOR_ARG);
    args.extend(paths.iter().map(String::as_str));
    args
}

fn commit_metas(
    runner: &dyn ProcessRunner,
    project: &Path,
    base: &str,
    metas: &[String],
) -> Result<(), UnityError> {
    git(runner, project, &with_paths(&[ADD], metas))?;
    let commit = ["commit", "--only", MESSAGE_FLAG, META_COMMIT_MESSAGE];
    git(runner, project, &with_paths(&commit, metas))?;
    let refspec = format!("{PUSH_REFSPEC_PREFIX}{base}");
    git(runner, project, &["push", ORIGIN_REMOTE, &refspec])?;
    Ok(())
}

/// One compile request through the bridge; never blocks on a closed editor.
fn request_refresh(
    project: &Path,
    timeout_seconds: u64,
    pause: &dyn Fn(Duration),
) -> Result<EditorRefreshReport, UnityError> {
    let alive = heartbeat_is_fresh(
        &read_heartbeat(project).unwrap_or_default(),
        Utc::now(),
        HEARTBEAT_STALE_SECONDS,
    );
    if !alive {
        return Ok(EditorRefreshReport::status(RefreshStatus::EditorClosed));
    }
    let id = unique_id(REFRESH_REQUEST_PREFIX);
    let answer = request_and_wait::<CompileResult>(
        &request_file(project, &id),
        &result_file(project, &id),
        EMPTY_REQUEST_BODY,
        Duration::from_secs(timeout_seconds),
        Duration::from_millis(REFRESH_POLL_MILLIS),
        pause,
        &mut || false,
    )?;
    let Some(result) = answer else {
        let mut report = EditorRefreshReport::status(RefreshStatus::Timeout);
        report.id = Some(id);
        return Ok(report);
    };
    let mut report = EditorRefreshReport::status(if result.ok {
        RefreshStatus::Ok
    } else {
        RefreshStatus::CompileErrors
    });
    report.id = Some(id);
    report.errors = Some(result.errors.len());
    Ok(report)
}

fn run_sync(
    runner: &dyn ProcessRunner,
    request: &UnitySyncRequest,
    report: &mut UnitySyncReport,
    pause: &dyn Fn(Duration),
) -> Result<(), UnityError> {
    let project = request.project.as_path();
    let base = request.base_branch.as_str();
    git(runner, project, &GIT_FETCH_PRUNE)?;
    let branch = git(runner, project, &GIT_CURRENT_BRANCH)?;
    let changed = tracked_changes(runner, project)?;
    let non_eol = non_eol_changes(runner, project)?;
    let ChangeClasses {
        metas,
        mut discard,
        other,
    } = classify_changes(&changed, &non_eol);
    if !metas.is_empty() && branch == base {
        commit_metas(runner, project, base, &metas)?;
        report.committed_meta = metas;
    } else {
        discard.extend(metas);
    }
    if !discard.is_empty() {
        git(runner, project, &with_paths(&[CHECKOUT], &discard))?;
        report.discarded = discard;
    }
    if !other.is_empty() {
        report.blocked = other;
        report.error = Some(BLOCKED_MESSAGE.to_string());
        return Ok(());
    }
    let target = match request.mode {
        UnitySyncMode::Checkout => request.target_ref.as_deref().unwrap_or(base),
        UnitySyncMode::Restore => base,
    };
    checkout_branch(runner, project, target, CheckoutRule::Sync)?;
    if git(runner, project, &GIT_CURRENT_BRANCH)? != HEAD_REF {
        fast_forward(runner, project, target)?;
    }
    report.editor_refresh = request_refresh(project, request.refresh_timeout_seconds, pause)?;
    report.passed = true;
    Ok(())
}

/// Cleans the Editor noise, then checks out the ref (or the base branch) and refreshes the editor.
/// A git failure or a dirty checkout is reported in the report, not as an `Err`.
pub fn sync_project(
    runner: &dyn ProcessRunner,
    request: &UnitySyncRequest,
) -> Result<UnitySyncReport, UnityError> {
    sync_project_pausing(runner, request, &std::thread::sleep)
}

/// [`sync_project`] with `pause` between two looks for the editor's answer.
fn sync_project_pausing(
    runner: &dyn ProcessRunner,
    request: &UnitySyncRequest,
    pause: &dyn Fn(Duration),
) -> Result<UnitySyncReport, UnityError> {
    let mut report = UnitySyncReport::new(request.mode, request.target_ref.clone());
    if let Err(error) = run_sync(runner, request, &mut report, pause) {
        report.passed = false;
        report.error = Some(error.to_string());
    }
    report.head_sha = git(runner, &request.project, &GIT_REV_PARSE).ok();
    Ok(report)
}

#[cfg(test)]
#[path = "../tests/unit/sync_tests.rs"]
mod tests;
