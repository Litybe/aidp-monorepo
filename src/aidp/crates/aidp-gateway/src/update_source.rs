//! Where the updater reads releases from: GitHub through the authenticated `gh` CLI.

use crate::models::constants::update::*;
use anyhow::{anyhow, bail, ensure, Context};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// Source of releases; the daemon uses [`GhReleaseSource`], tests a fake.
pub trait ReleaseSource: Send + Sync {
    /// Tag of the latest published release.
    fn latest_tag(&self) -> anyhow::Result<String>;
    /// Puts the manifest and the extracted package of `tag` under `dest`.
    fn fetch(&self, tag: &str, dest: &Path) -> anyhow::Result<()>;
}

pub struct GhReleaseSource;

fn drain<R: Read + Send + 'static>(stream: Option<R>) -> JoinHandle<Vec<u8>> {
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        if let Some(mut stream) = stream {
            let _ = stream.read_to_end(&mut bytes);
        }
        bytes
    })
}

/// Runs `command` for at most `limit`; past it the process is killed and reaped.
fn run(command: &mut Command, limit: Duration) -> anyhow::Result<String> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .context("spawn failed")?;
    let (out, err) = (drain(child.stdout.take()), drain(child.stderr.take()));
    let started = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if started.elapsed() >= limit {
            let _ = child.kill();
            let _ = child.wait();
            bail!("{TIMEOUT_MESSAGE}: {} s", limit.as_secs());
        }
        std::thread::sleep(Duration::from_millis(WAIT_POLL_MS));
    };
    let stdout = out.join().unwrap_or_default();
    let stderr = err.join().unwrap_or_default();
    ensure!(
        status.success(),
        "{}",
        String::from_utf8_lossy(&stderr).trim()
    );
    Ok(String::from_utf8_lossy(&stdout).trim().to_string())
}

fn tar_program() -> PathBuf {
    match std::env::var_os(SYSTEM_ROOT_ENV) {
        Some(root) if cfg!(windows) => PathBuf::from(root).join(TAR_WINDOWS_RELATIVE),
        _ => PathBuf::from(TAR_PROGRAM),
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
        ensure!(!escapes, "{UNSAFE_ENTRY_MESSAGE}: {entry}");
    }
    Ok(())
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
            Duration::from_secs(CHECK_TIMEOUT_SECS),
        )?;
        ensure!(!tag.is_empty(), NO_RELEASE_MESSAGE);
        Ok(tag)
    }

    fn fetch(&self, tag: &str, dest: &Path) -> anyhow::Result<()> {
        std::fs::create_dir_all(dest)?;
        run(
            Command::new(crate::models::constants::process::GH_PROGRAM)
                .args([GH_RELEASE, GH_DOWNLOAD, tag, GH_REPO_FLAG, RELEASE_REPO])
                .args([GH_PATTERN_FLAG, MANIFEST_FILE, GH_PATTERN_FLAG, ZIP_PATTERN])
                .arg(GH_DIR_FLAG)
                .arg(dest),
            Duration::from_secs(DOWNLOAD_TIMEOUT_SECS),
        )?;
        let zip = std::fs::read_dir(dest)?
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .find(|path| path.extension().is_some_and(|ext| ext == "zip"))
            .ok_or_else(|| anyhow!(NO_ZIP_MESSAGE))?;
        let tar_limit = Duration::from_secs(TAR_TIMEOUT_SECS);
        let listing = run(
            Command::new(tar_program()).arg(TAR_LIST_FLAG).arg(&zip),
            tar_limit,
        )?;
        ensure_safe_entries(&listing)?;
        run(
            Command::new(tar_program())
                .arg(TAR_EXTRACT_FLAG)
                .arg(&zip)
                .arg(TAR_DIR_FLAG)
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
