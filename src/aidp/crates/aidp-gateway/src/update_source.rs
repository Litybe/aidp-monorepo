//! Where the updater reads releases from: GitHub through the authenticated `gh` CLI.

use crate::models::constants::update::*;
use crate::models::enums::update_error::UpdateError;
use aidp_api_types::models::constants::update_package::MANIFEST_FILE;
use aidp_core::bounded_process::run_bounded;
use aidp_integrations::models::constants::gh_args::JQ_FLAG;
use aidp_integrations::models::constants::gh_args::JSON_FLAG;
use aidp_integrations::models::constants::gh_args::REPO_FLAG;
use aidp_integrations::models::constants::gh_args::VIEW_COMMAND;
use anyhow::{anyhow, ensure, Context};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

/// Source of releases; the daemon uses [`GhReleaseSource`], tests a fake.
pub trait ReleaseSource: Send + Sync {
    /// Tag of the latest published release.
    fn latest_tag(&self) -> anyhow::Result<String>;
    /// Puts the manifest and the extracted package of `tag` under `dest`.
    fn fetch(&self, tag: &str, dest: &Path) -> anyhow::Result<()>;
}

pub struct GhReleaseSource;

/// Runs `command` for at most `limit` and returns its trimmed stdout.
fn run(command: &mut Command, limit: Duration) -> anyhow::Result<String> {
    let output = run_bounded(command, limit).context("spawn failed")?;
    ensure!(
        !output.timed_out(),
        "command timed out: {} s",
        limit.as_secs()
    );
    ensure!(output.success(), "{}", output.stderr_text().trim());
    Ok(output.stdout_text().trim().to_string())
}

/// A `gh release view` failure that only says the repo has no release becomes its own type.
fn release_failure(error: anyhow::Error) -> anyhow::Error {
    if error.to_string().contains(GH_NO_RELEASE_STDERR) {
        return UpdateError::NoRelease.into();
    }
    error
}

fn tar_program() -> PathBuf {
    match std::env::var_os(SYSTEM_ROOT_ENV) {
        Some(root) if cfg!(windows) => PathBuf::from(root).join(TAR_WINDOWS_RELATIVE),
        _ => PathBuf::from("tar"),
    }
}

/// Refuses archive entries that would land outside the destination: absolute, `..`, drive letters.
pub fn ensure_safe_entries(listing: &str) -> anyhow::Result<()> {
    for entry in listing
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
    {
        let escapes = entry.starts_with(['/', '\\'])
            || entry
                .split(['/', '\\'])
                .any(|part| part == ".." || part.contains(':'));
        ensure!(!escapes, "archive entry escapes the package: {entry}");
    }
    Ok(())
}

impl ReleaseSource for GhReleaseSource {
    fn latest_tag(&self) -> anyhow::Result<String> {
        let tag = run(
            Command::new(crate::models::constants::process::GH_PROGRAM).args([
                GH_RELEASE,
                VIEW_COMMAND,
                REPO_FLAG,
                RELEASE_REPO,
                JSON_FLAG,
                "tagName",
                JQ_FLAG,
                ".tagName",
            ]),
            Duration::from_secs(CHECK_TIMEOUT_SECS),
        )
        .map_err(release_failure)?;
        ensure!(!tag.is_empty(), UpdateError::NoRelease);
        Ok(tag)
    }

    fn fetch(&self, tag: &str, dest: &Path) -> anyhow::Result<()> {
        std::fs::create_dir_all(dest)?;
        run(
            Command::new(crate::models::constants::process::GH_PROGRAM)
                .args([GH_RELEASE, "download", tag, REPO_FLAG, RELEASE_REPO])
                .args([GH_PATTERN_FLAG, MANIFEST_FILE, GH_PATTERN_FLAG, ZIP_PATTERN])
                .arg("-D")
                .arg(dest),
            Duration::from_secs(DOWNLOAD_TIMEOUT_SECS),
        )?;
        let zip = std::fs::read_dir(dest)?
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .find(|path| path.extension().is_some_and(|ext| ext == "zip"))
            .ok_or_else(|| anyhow!("the release carries no package zip"))?;
        let tar_limit = Duration::from_secs(TAR_TIMEOUT_SECS);
        let listing = run(Command::new(tar_program()).arg("-tf").arg(&zip), tar_limit)?;
        ensure_safe_entries(&listing)?;
        run(
            Command::new(tar_program())
                .arg("-xf")
                .arg(&zip)
                .arg("-C")
                .arg(dest),
            tar_limit,
        )?;
        std::fs::remove_file(zip)?;
        Ok(())
    }
}

#[cfg(test)]
#[path = "../tests/unit/update_source_tests.rs"]
mod tests;
