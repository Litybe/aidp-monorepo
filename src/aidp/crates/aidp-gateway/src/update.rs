//! Update detection, download and install request. The daemon checks the latest release, downloads
//! and verifies its package under `<state_dir>/updates/<version>/`, and writes `apply.json`; the
//! launcher applies it.

use crate::models::constants::update::*;
use crate::models::update_apply_file::UpdateApplyFile;
use crate::models::update_apply_request::UpdateApplyRequest;
use crate::models::update_last_error::UpdateLastError;
use crate::models::update_manifest::UpdateManifest;
use crate::update_source::ReleaseSource;
use aidp_api_types::{UpdateState, UpdateStatus, UpdateWhen};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use tiny_http::Method;

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// `x.y.z` (a leading `v` allowed) as comparable numbers.
pub fn parse_version(text: &str) -> Option<(u64, u64, u64)> {
    let mut parts = text.trim().trim_start_matches(TAG_PREFIX).split('.');
    let triple = (
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
    );
    parts.next().is_none().then_some(triple)
}

/// Whether `latest` is strictly newer than `current`; an unparsable side is never newer.
pub fn is_newer(latest: &str, current: &str) -> bool {
    matches!((parse_version(latest), parse_version(current)), (Some(l), Some(c)) if l > c)
}

/// The daemon is idle when no session runs and none waits in the queue.
pub fn is_idle(running: usize, queued: usize) -> bool {
    running == 0 && queued == 0
}

fn sha256_hex(path: &Path) -> std::io::Result<String> {
    let mut hasher = Sha256::new();
    std::io::copy(&mut std::fs::File::open(path)?, &mut hasher)?;
    Ok(format!("{:x}", hasher.finalize()))
}

/// Reads `manifest.json` of `dir` and checks every listed file exists with the listed size and sha256.
pub fn verify_package(dir: &Path) -> anyhow::Result<UpdateManifest> {
    let text = std::fs::read_to_string(dir.join(MANIFEST_FILE))?;
    let manifest: UpdateManifest = serde_json::from_str(text.trim_start_matches('\u{feff}'))?;
    for file in &manifest.files {
        let relative = Path::new(&file.path);
        let safe = relative
            .components()
            .all(|part| matches!(part, Component::Normal(_)));
        anyhow::ensure!(safe, "{UNSAFE_PATH_MESSAGE}: {}", file.path);
        let path = dir.join(relative);
        let size = std::fs::metadata(&path)
            .map_err(|error| anyhow::anyhow!("{}: {error}", file.path))?
            .len();
        anyhow::ensure!(
            size == file.size,
            "{}: size {size}, expected {}",
            file.path,
            file.size
        );
        let digest = sha256_hex(&path)?;
        anyhow::ensure!(
            digest.eq_ignore_ascii_case(&file.sha256),
            "{}: sha256 mismatch",
            file.path
        );
    }
    Ok(manifest)
}

fn collect_files(root: &Path, dir: &Path, found: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            collect_files(root, &path, found)?;
        } else if let Ok(relative) = path.strip_prefix(root) {
            found.push(relative.to_path_buf());
        }
    }
    Ok(())
}

/// Refuses an extracted package holding a file the manifest does not list (the manifest itself aside).
pub fn ensure_only_listed(dir: &Path, manifest: &UpdateManifest) -> anyhow::Result<()> {
    let mut found = Vec::new();
    collect_files(dir, dir, &mut found)?;
    for relative in found {
        let listed = relative == Path::new(MANIFEST_FILE)
            || manifest
                .files
                .iter()
                .any(|file| Path::new(&file.path) == relative);
        anyhow::ensure!(listed, "{UNLISTED_FILE_MESSAGE}: {}", relative.display());
    }
    Ok(())
}

#[derive(Default)]
struct Inner {
    latest_tag: Option<String>,
    checked_at: Option<Instant>,
    busy: bool,
    downloading: bool,
    error: Option<String>,
}

pub struct Updater {
    dir: PathBuf,
    source: Arc<dyn ReleaseSource>,
    current: String,
    ttl: Duration,
    inner: Mutex<Inner>,
}

/// Releases `busy` and `downloading` however `refresh` ends, panic included.
struct BusyGuard<'a>(&'a Updater);

impl Drop for BusyGuard<'_> {
    fn drop(&mut self) {
        let mut inner = lock(&self.0.inner);
        inner.busy = false;
        inner.downloading = false;
    }
}

impl Updater {
    pub fn new(state_dir: &Path, source: Arc<dyn ReleaseSource>) -> Arc<Self> {
        Self::with_current(state_dir, source, CURRENT_VERSION)
    }

    pub fn with_current(
        state_dir: &Path,
        source: Arc<dyn ReleaseSource>,
        current: &str,
    ) -> Arc<Self> {
        Arc::new(Self {
            dir: state_dir.join(UPDATES_DIR),
            source,
            current: current.to_string(),
            ttl: Duration::from_secs(CHECK_TTL_SECS),
            inner: Mutex::new(Inner::default()),
        })
    }

    fn latest_version(inner: &Inner) -> Option<String> {
        inner
            .latest_tag
            .as_ref()
            .map(|tag| tag.trim_start_matches(TAG_PREFIX).to_string())
    }

    fn read_json<T: serde::de::DeserializeOwned>(&self, name: &str) -> Option<T> {
        let text = std::fs::read_to_string(self.dir.join(name)).ok()?;
        serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()
    }

    /// Starts a check on a thread when the cache is stale and none runs.
    pub fn spawn_refresh_if_stale(self: &Arc<Self>, force: bool) {
        {
            let mut inner = lock(&self.inner);
            let fresh = inner
                .checked_at
                .is_some_and(|at| at.elapsed() < self.ttl && !force);
            if inner.busy || fresh {
                return;
            }
            inner.busy = true;
        }
        let this = Arc::clone(self);
        std::thread::spawn(move || this.refresh());
    }

    /// Checks the latest release and downloads its package when newer and not yet on disk.
    pub fn refresh(&self) {
        let _release = BusyGuard(self);
        lock(&self.inner).busy = true;
        let result = self.source.latest_tag();
        let mut inner = lock(&self.inner);
        inner.checked_at = Some(Instant::now());
        match result {
            Ok(tag) => {
                inner.latest_tag = Some(tag);
                inner.error = None;
            }
            // A repo without any release is a calm state, not a failure.
            Err(error)
                if [NO_RELEASE_MESSAGE, GH_NO_RELEASE_STDERR]
                    .iter()
                    .any(|quiet| error.to_string().contains(quiet)) =>
            {
                inner.latest_tag = None;
                inner.error = None;
            }
            Err(error) => inner.error = Some(error.to_string()),
        }
        let wanted = Self::latest_version(&inner)
            .filter(|version| is_newer(version, &self.current))
            .zip(inner.latest_tag.clone());
        let todo = wanted.filter(|(version, _)| verify_package(&self.dir.join(version)).is_err());
        if todo.is_some() {
            inner.downloading = true;
        }
        drop(inner);
        let outcome = todo.map(|(version, tag)| self.download(&version, &tag));
        if let Some(Err(error)) = outcome {
            lock(&self.inner).error = Some(error.to_string());
        }
    }

    fn download(&self, version: &str, tag: &str) -> anyhow::Result<()> {
        let applying: Option<UpdateApplyFile> = self.read_json(APPLY_FILE);
        if applying.is_some_and(|file| file.version == version) {
            return Ok(());
        }
        let target = self.dir.join(version);
        let temp = self.dir.join(format!("{version}{TEMP_SUFFIX}"));
        let _ = std::fs::remove_dir_all(&temp);
        let _ = std::fs::remove_dir_all(&target);
        let built = (|| {
            self.source.fetch(tag, &temp)?;
            let manifest = verify_package(&temp)?;
            anyhow::ensure!(manifest.version == version, VERSION_MISMATCH_MESSAGE);
            ensure_only_listed(&temp, &manifest)?;
            std::fs::rename(&temp, &target)?;
            Ok(())
        })();
        if built.is_err() {
            let _ = std::fs::remove_dir_all(&temp);
        }
        built
    }

    /// The package of the latest release, when on disk and valid.
    fn ready_package(&self) -> Option<(String, PathBuf)> {
        let version = Self::latest_version(&lock(&self.inner))?;
        let dir = self.dir.join(&version);
        verify_package(&dir).ok().map(|_| (version, dir))
    }

    pub fn status(self: &Arc<Self>, idle: bool) -> UpdateStatus {
        self.spawn_refresh_if_stale(false);
        let inner = lock(&self.inner);
        let latest = Self::latest_version(&inner);
        let available = latest
            .as_deref()
            .is_some_and(|version| is_newer(version, &self.current));
        let apply: Option<UpdateApplyFile> = self.read_json(APPLY_FILE);
        let last_error: Option<UpdateLastError> = self.read_json(LAST_ERROR_FILE);
        let downloaded = available
            && latest
                .as_deref()
                .is_some_and(|version| self.dir.join(version).join(MANIFEST_FILE).is_file());
        let error = inner
            .error
            .clone()
            .or_else(|| last_error.map(|failure| failure.error));
        let state = match (
            &apply,
            inner.downloading || (inner.busy && !available),
            &error,
            downloaded,
        ) {
            (Some(file), _, _, _) if file.applying => UpdateState::Applying,
            (Some(_), _, _, _) => UpdateState::Pending,
            (None, true, _, _) => UpdateState::Downloading,
            (None, false, Some(_), _) => UpdateState::Error,
            (None, false, None, true) => UpdateState::Downloaded,
            _ => UpdateState::Idle,
        };
        UpdateStatus {
            current: self.current.clone(),
            latest,
            latest_tag: inner.latest_tag.clone(),
            available,
            state,
            error,
            pending_when: apply.map(|file| file.when),
            idle,
        }
    }

    /// Writes `apply.json` for the verified package of the latest release.
    pub fn request_apply(&self, when: UpdateWhen) -> anyhow::Result<()> {
        let running: Option<UpdateApplyFile> = self.read_json(APPLY_FILE);
        anyhow::ensure!(!running.is_some_and(|file| file.applying), APPLYING_MESSAGE);
        anyhow::ensure!(!lock(&self.inner).downloading, DOWNLOADING_MESSAGE);
        let (version, dir) = self
            .ready_package()
            .filter(|(version, _)| is_newer(version, &self.current))
            .ok_or_else(|| anyhow::anyhow!(NO_PACKAGE_MESSAGE))?;
        let file = UpdateApplyFile {
            version,
            dir: dir.display().to_string(),
            when,
            applying: false,
        };
        let temp = self.dir.join(format!("{APPLY_FILE}{TEMP_SUFFIX}"));
        std::fs::write(&temp, serde_json::to_vec_pretty(&file)?)?;
        let _ = std::fs::remove_file(self.dir.join(LAST_ERROR_FILE));
        std::fs::rename(&temp, self.dir.join(APPLY_FILE))?;
        lock(&self.inner).error = None;
        Ok(())
    }
}

fn error_reply(status: u16, message: impl ToString) -> (u16, Value) {
    (status, json!({ "error": message.to_string() }))
}

/// Answers `/api/update[...]`; `None` for any other route. The two POSTs accept loopback peers only.
pub fn handle(
    app: &crate::http::App,
    method: &Method,
    path: &str,
    body: &Value,
    peer: Option<std::net::IpAddr>,
) -> Option<(u16, Value)> {
    let segments: Vec<&str> = path
        .trim_start_matches("/api")
        .trim_matches('/')
        .split('/')
        .collect();
    let idle = || is_idle(app.sessions.running_count(), app.sessions.queue_depth());
    let status = |code: u16| (code, json!(app.updater.status(idle())));
    match (method, segments.as_slice()) {
        (Method::Get, [SEGMENT_UPDATE]) => Some(status(HTTP_OK)),
        (Method::Post, [SEGMENT_UPDATE, action @ (SEGMENT_DOWNLOAD | SEGMENT_APPLY)]) => {
            if !crate::http::shutdown_peer_allowed(peer) {
                return Some(error_reply(HTTP_FORBIDDEN, NOT_LOOPBACK_MESSAGE));
            }
            if *action == SEGMENT_DOWNLOAD {
                app.updater.spawn_refresh_if_stale(true);
                return Some(status(HTTP_ACCEPTED));
            }
            let Ok(request) = serde_json::from_value::<UpdateApplyRequest>(body.clone()) else {
                return Some(error_reply(HTTP_BAD_REQUEST, BAD_BODY_MESSAGE));
            };
            Some(match app.updater.request_apply(request.when) {
                Ok(()) => status(HTTP_OK),
                Err(error) => error_reply(HTTP_CONFLICT, error),
            })
        }
        _ => None,
    }
}

#[cfg(test)]
#[path = "../tests/unit/update_tests.rs"]
mod tests;
