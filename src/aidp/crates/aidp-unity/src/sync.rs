//! Local editor sync: clears the Editor noise of the main checkout, then puts it on a ref or back
//! on the base branch and asks the open editor to refresh.

use crate::bridge_file::{read_json, unique_id, write_atomic};
use crate::error::UnityError;
use crate::git::{git, git_raw, git_succeeds};
use crate::models::constants::bridge::{EMPTY_REQUEST_BODY, JSON_EXTENSION};
use crate::models::constants::ready::{
    COMPILE_REQUESTS_DIR, COMPILE_RESULTS_DIR, GIT_CHECKOUT, GIT_PATH_SEPARATOR, GIT_REMOTE_PREFIX,
    GIT_REV_PARSE, NUL_SEPARATOR,
};
use crate::models::constants::sync::*;
use crate::models::enums::UnitySyncMode;
use crate::models::{
    ChangeClasses, CompileResult, EditorRefreshReport, UnitySyncReport, UnitySyncRequest,
};
use crate::ready::{heartbeat_is_fresh, join_parts, read_heartbeat};
use aidp_core::process_runner::ProcessRunner;
use chrono::Utc;
use std::collections::HashSet;
use std::path::Path;
use std::time::{Duration, Instant};

/// Tracked paths modified (staged or not), untracked files left out.
pub fn tracked_changes(
    runner: &dyn ProcessRunner,
    project: &Path,
) -> Result<Vec<String>, UnityError> {
    let raw = git_raw(runner, project, &GIT_STATUS_ARGS)?;
    let mut paths = Vec::new();
    let mut entries = raw.split(NUL_SEPARATOR);
    while let Some(entry) = entries.next() {
        let Some(path) = entry.get(3..).filter(|path| !path.is_empty()) else {
            continue;
        };
        paths.push(path.to_string());
        if entry.starts_with(['R', 'C']) {
            entries.next();
        }
    }
    Ok(paths)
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

fn is_settings_asset(path: &str) -> bool {
    path.strip_prefix(SETTINGS_PREFIX)
        .is_some_and(|rest| rest.ends_with(SETTINGS_SUFFIX) && !rest.contains(PATH_SLASH))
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
        if path == NEVER_COMMIT
            || path == PACKAGES_LOCK
            || is_settings_asset(path)
            || !real.contains(path.as_str())
        {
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
    args.push(GIT_PATH_SEPARATOR);
    args.extend(paths.iter().map(String::as_str));
    args
}

fn commit_metas(
    runner: &dyn ProcessRunner,
    project: &Path,
    base: &str,
    metas: &[String],
) -> Result<(), UnityError> {
    git(runner, project, &with_paths(&[GIT_ADD], metas))?;
    let mut commit = GIT_COMMIT_ONLY.to_vec();
    commit.extend([GIT_MESSAGE_FLAG, META_COMMIT_MESSAGE]);
    git(runner, project, &with_paths(&commit, metas))?;
    let refspec = format!("{PUSH_REFSPEC_PREFIX}{base}");
    git(runner, project, &[GIT_PUSH[0], GIT_PUSH[1], &refspec])?;
    Ok(())
}

fn checkout_target(
    runner: &dyn ProcessRunner,
    project: &Path,
    target: &str,
) -> Result<(), UnityError> {
    if git_succeeds(runner, project, &[GIT_CHECKOUT, target]) {
        return Ok(());
    }
    let remote = format!("{GIT_REMOTE_PREFIX}{target}");
    git(
        runner,
        project,
        &[GIT_CHECKOUT, GIT_CHECKOUT_FORCE_NEW, target, &remote],
    )
    .map(|_| ())
}

/// One compile request through the bridge; never blocks on a closed editor.
fn request_refresh(
    project: &Path,
    timeout_seconds: u64,
    pause: &dyn Fn(Duration),
) -> Result<EditorRefreshReport, UnityError> {
    let alive = heartbeat_is_fresh(
        &read_heartbeat(project),
        Utc::now(),
        HEARTBEAT_STALE_SECONDS,
    );
    if !alive {
        return Ok(EditorRefreshReport::status(REFRESH_EDITOR_CLOSED));
    }
    let id = unique_id(REFRESH_REQUEST_PREFIX);
    let file = format!("{id}.{JSON_EXTENSION}");
    write_atomic(
        &join_parts(project, &COMPILE_REQUESTS_DIR).join(&file),
        EMPTY_REQUEST_BODY,
    )?;
    let result_path = join_parts(project, &COMPILE_RESULTS_DIR).join(&file);
    let deadline = Instant::now() + Duration::from_secs(timeout_seconds);
    loop {
        if let Some(result) = read_json::<CompileResult>(&result_path) {
            let mut report = EditorRefreshReport::status(if result.ok {
                REFRESH_OK
            } else {
                REFRESH_COMPILE_ERRORS
            });
            report.id = Some(id);
            report.errors = Some(result.errors.len());
            return Ok(report);
        }
        if Instant::now() >= deadline {
            let mut report = EditorRefreshReport::status(REFRESH_TIMEOUT);
            report.id = Some(id);
            return Ok(report);
        }
        pause(Duration::from_millis(REFRESH_POLL_MILLIS));
    }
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
        git(runner, project, &with_paths(&[GIT_CHECKOUT], &discard))?;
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
    checkout_target(runner, project, target)?;
    if git(runner, project, &GIT_CURRENT_BRANCH)? != DETACHED_HEAD {
        let remote = format!("{GIT_REMOTE_PREFIX}{target}");
        git(
            runner,
            project,
            &[GIT_MERGE_FF_ONLY[0], GIT_MERGE_FF_ONLY[1], &remote],
        )?;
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
