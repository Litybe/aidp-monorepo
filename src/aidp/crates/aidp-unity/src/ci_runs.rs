//! The folder of CI test runs shared by the CLI (writer) and the daemon (reader).

use crate::ci_fold::fold_progress;
use crate::models::constants::ci_tests::*;
use crate::models::enums::{CiRunState, TestPlatform};
use crate::models::{CiPlatformFold, CiRunInfo, CiRunView, CiTestsReport};
use aidp_util::time::{iso_of_millis, millis_of};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// `~/.aidp/ci-tests`.
pub fn default_root() -> Option<PathBuf> {
    aidp_util::paths::home_dir().map(|home| home.join(HOME_AIDP_FOLDER).join(CI_TESTS_FOLDER))
}

/// The folder of `run_id`; `None` when the id cannot name a folder.
pub fn run_dir(root: &Path, run_id: &str) -> Option<PathBuf> {
    let safe = !run_id.is_empty() && run_id.chars().all(|c| c.is_ascii_alphanumeric());
    safe.then(|| root.join(run_id))
}

pub fn progress_file(dir: &Path, platform: TestPlatform) -> PathBuf {
    dir.join(format!("{}.{PROGRESS_EXTENSION}", platform.as_str()))
}

/// The readable runs, most recently started first.
fn runs(root: &Path) -> Vec<(PathBuf, CiRunInfo)> {
    let Ok(entries) = std::fs::read_dir(root) else {
        return Vec::new();
    };
    let mut runs: Vec<(PathBuf, CiRunInfo)> = entries
        .flatten()
        .filter_map(|entry| Some((entry.path(), read_info(&entry.path())?)))
        .collect();
    runs.sort_by(|a, b| b.1.started_at.cmp(&a.1.started_at));
    runs
}

pub fn read_info(dir: &Path) -> Option<CiRunInfo> {
    serde_json::from_slice(&std::fs::read(dir.join(RUN_FILE)).ok()?).ok()
}

/// Removes every run folder but `current` and the newest others, [`KEPT_RUNS`] in all.
pub fn prune(root: &Path, current: &Path) {
    let Ok(entries) = std::fs::read_dir(root) else {
        return;
    };
    let mut others: Vec<(Option<String>, PathBuf)> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_dir() && path != current)
        .map(|path| (read_info(&path).map(|info| info.started_at), path))
        .collect();
    others.sort_by(|a, b| b.0.cmp(&a.0));
    for (_, path) in others.into_iter().skip(KEPT_RUNS - 1) {
        if let Err(error) = std::fs::remove_dir_all(&path) {
            tracing::warn!(%error, path = %path.display(), "old CI test run not removed");
        }
    }
}

fn fold_file(dir: &Path, platform: TestPlatform, now_millis: i64) -> Option<CiPlatformFold> {
    let bytes = std::fs::read(progress_file(dir, platform)).ok()?;
    Some(fold_progress(
        platform,
        &String::from_utf8_lossy(&bytes),
        now_millis,
    ))
}

/// Size of the progress files of each run folder, to see that one was written.
pub fn progress_sizes(root: &Path) -> BTreeMap<PathBuf, u64> {
    let Ok(entries) = std::fs::read_dir(root) else {
        return BTreeMap::new();
    };
    entries
        .flatten()
        .map(|entry| {
            let dir = entry.path();
            let size = TestPlatform::All
                .expand()
                .into_iter()
                .filter_map(|platform| std::fs::metadata(progress_file(&dir, platform)).ok())
                .map(|metadata| metadata.len())
                .sum();
            (dir, size)
        })
        .collect()
}

/// The latest run of repository `repository_name` whose branch `is_branch` accepts.
pub fn latest_report(
    root: &Path,
    repository_name: &str,
    is_branch: impl Fn(&str) -> bool,
    now_millis: i64,
) -> Option<CiTestsReport> {
    let mut runs = runs(root).into_iter();
    let (dir, info) = runs.find(|(_, info)| {
        let name = info.repository.rsplit('/').next().unwrap_or_default();
        name.eq_ignore_ascii_case(repository_name) && is_branch(&info.branch)
    })?;
    let earlier: Vec<PathBuf> = runs
        .filter(|(_, other)| other.repository == info.repository)
        .map(|(dir, _)| dir)
        .collect();
    let mut last_write = millis_of(&info.started_at).unwrap_or_default();
    let mut platforms = Vec::new();
    for platform in TestPlatform::All.expand() {
        let Some(mut fold) = fold_file(&dir, platform, now_millis) else {
            continue;
        };
        last_write = last_write.max(fold.last_at.unwrap_or_default());
        fold.progress.previous_seconds = earlier
            .iter()
            .filter_map(|other| fold_file(other, platform, now_millis))
            .find(|other| other.progress.finished)
            .map(|other| other.progress.seconds);
        platforms.push(fold.progress);
    }
    // PlayMode is played last: without it the run is only between two platforms, or was cancelled.
    let played_last = platforms
        .iter()
        .any(|platform| platform.platform == TestPlatform::PlayMode.as_str());
    let state = if played_last && platforms.iter().all(|platform| platform.finished) {
        CiRunState::Finished
    } else if now_millis - last_write > STALE_MILLIS {
        CiRunState::Interrupted
    } else {
        CiRunState::Running
    };
    Some(CiTestsReport {
        run: CiRunView {
            id: info.run_id,
            url: info.url,
            branch: info.branch,
            updated_at: iso_of_millis(last_write).unwrap_or_else(|| info.started_at.clone()),
            started_at: info.started_at,
            state,
        },
        platforms,
    })
}

#[cfg(test)]
#[path = "../tests/unit/ci_runs_tests.rs"]
mod tests;
