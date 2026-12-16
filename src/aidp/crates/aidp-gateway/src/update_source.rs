//! Where the updater reads releases from: GitHub through the authenticated `gh` CLI.

use crate::models::constants::update::*;
use anyhow::{anyhow, ensure, Context};
use std::path::{Path, PathBuf};
use std::process::Command;

/// Source of releases; the daemon uses [`GhReleaseSource`], tests a fake.
pub trait ReleaseSource: Send + Sync {
    /// Tag of the latest published release.
    fn latest_tag(&self) -> anyhow::Result<String>;
    /// Puts the manifest and the extracted package of `tag` under `dest`.
    fn fetch(&self, tag: &str, dest: &Path) -> anyhow::Result<()>;
}

pub struct GhReleaseSource;

fn run(command: &mut Command) -> anyhow::Result<String> {
    let output = command.output().context("spawn failed")?;
    ensure!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr).trim()
    );
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

fn tar_program() -> PathBuf {
    match std::env::var_os(SYSTEM_ROOT_ENV) {
        Some(root) if cfg!(windows) => PathBuf::from(root).join(TAR_WINDOWS_RELATIVE),
        _ => PathBuf::from(TAR_PROGRAM),
    }
}

impl ReleaseSource for GhReleaseSource {
    fn latest_tag(&self) -> anyhow::Result<String> {
        let tag = run(
            Command::new(crate::models::constants::process::GH_PROGRAM).args([
                GH_RELEASE,
                GH_VIEW,
                GH_REPO_FLAG,
                RELEASE_REPO,
                GH_JSON_FLAG,
                GH_TAG_FIELD,
                GH_JQ_FLAG,
                GH_TAG_JQ,
            ]),
        )?;
        ensure!(!tag.is_empty(), NO_RELEASE_MESSAGE);
        Ok(tag)
    }

    fn fetch(&self, tag: &str, dest: &Path) -> anyhow::Result<()> {
        std::fs::create_dir_all(dest)?;
        run(Command::new(crate::models::constants::process::GH_PROGRAM)
            .args([GH_RELEASE, GH_DOWNLOAD, tag, GH_REPO_FLAG, RELEASE_REPO])
            .args([GH_PATTERN_FLAG, MANIFEST_FILE, GH_PATTERN_FLAG, ZIP_PATTERN])
            .arg(GH_DIR_FLAG)
            .arg(dest))?;
        let zip = std::fs::read_dir(dest)?
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .find(|path| path.extension().is_some_and(|ext| ext == "zip"))
            .ok_or_else(|| anyhow!(NO_ZIP_MESSAGE))?;
        run(Command::new(tar_program())
            .arg(TAR_EXTRACT_FLAG)
            .arg(&zip)
            .arg(TAR_DIR_FLAG)
            .arg(dest))?;
        std::fs::remove_file(zip)?;
        Ok(())
    }
}
