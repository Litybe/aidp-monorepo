//! `~/.aidp/config.json` as one JSON document: read as is, rewritten whole with a `.bak` of the
//! previous copy (secrets included, like the file), every key but the ones the caller replaces kept.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use aidp_agents::ProvidersConfig;
use serde_json::Value;

use crate::models::constants::provider_settings::{BACKUP_SUFFIX, MESSAGE_NO_HOME};
use crate::models::enums::{ApiStatus, ProviderSettingsFailure, SettingsFailure};

const EMPTY_DOCUMENT: &str = "{}";
const TMP_SUFFIX: &str = ".tmp";
#[cfg(unix)]
const OWNER_ONLY_MODE: u32 = 0o600;
#[cfg(unix)]
const MODE_MASK: u32 = 0o777;

type Failure = ProviderSettingsFailure;

static UPDATE_LOCK: Mutex<()> = Mutex::new(());

/// Held from the read to the write of every rewrite of `config.json`, whichever page asks for it.
pub fn lock_updates() -> MutexGuard<'static, ()> {
    UPDATE_LOCK.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The config file of the user, `None` when there is no home directory.
pub fn config_file() -> Option<PathBuf> {
    aidp_util::paths::home_dir().map(|home| ProvidersConfig::config_path(&home))
}

/// [`config_file`], or the failure of a write that has nowhere to go.
pub fn require_config_file() -> Result<PathBuf, Failure> {
    config_file().ok_or_else(|| Failure::Api(ApiStatus::Config, MESSAGE_NO_HOME.to_string()))
}

/// The text of `file`, `fallback` when it does not exist; `409` when it is not text.
pub fn read_text(file: &Path, fallback: &str) -> Result<String, SettingsFailure> {
    match aidp_state::read_text_file(file) {
        Ok(text) => Ok(text),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(fallback.to_string()),
        Err(error) if error.kind() == std::io::ErrorKind::InvalidData => Err(SettingsFailure::Api(
            ApiStatus::Conflict,
            format!("{} cannot be edited: {error}", file.display()),
        )),
        Err(error) => Err(SettingsFailure::Api(ApiStatus::Io, error.to_string())),
    }
}

/// The file as a JSON object; a missing file is an empty one, an unreadable one a `409`.
pub fn load_document(file: &Path) -> Result<Value, Failure> {
    let text = read_text(file, EMPTY_DOCUMENT)?;
    let name = file
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_default();
    match serde_json::from_str::<Value>(&text) {
        Ok(document) if document.is_object() => Ok(document),
        Ok(_) => Err(Failure::Api(
            ApiStatus::Conflict,
            format!("{name} cannot be edited: the top level is not an object"),
        )),
        Err(error) => Err(Failure::Api(
            ApiStatus::Conflict,
            format!("{name} cannot be edited: {error}"),
        )),
    }
}

/// The copy kept next to `file` before a rewrite.
pub fn backup_path(file: &Path) -> PathBuf {
    let mut backup = file.as_os_str().to_owned();
    backup.push(BACKUP_SUFFIX);
    PathBuf::from(backup)
}

/// A file holding secrets: created with `permissions` (owner only on Unix when there are none), restricted before the first byte, flushed to disk.
fn write_private(
    path: &Path,
    bytes: &[u8],
    permissions: Option<&std::fs::Permissions>,
) -> std::io::Result<()> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        options.mode(permissions.map_or(OWNER_ONLY_MODE, |kept| kept.mode() & MODE_MASK));
    }
    let mut handle = options.open(path)?;
    if let Some(kept) = permissions {
        handle.set_permissions(kept.clone())?;
    }
    handle.write_all(bytes)?;
    handle.sync_all()
}

/// Replaces `file` atomically with `document`, after copying the previous file to its `.bak`. A
/// symlinked `file` is followed: the link's target is rewritten and the link stays.
pub fn write_document(file: &Path, document: &Value) -> Result<(), Failure> {
    let io = |error: std::io::Error| Failure::Api(ApiStatus::Io, error.to_string());
    let mut text = serde_json::to_string_pretty(document)
        .map_err(|error| Failure::Api(ApiStatus::Internal, error.to_string()))?;
    text.push('\n');
    let target = std::fs::canonicalize(file).unwrap_or_else(|_| file.to_path_buf());
    if let Some(directory) = target.parent() {
        std::fs::create_dir_all(directory).map_err(io)?;
    }
    let permissions = std::fs::metadata(&target)
        .ok()
        .map(|metadata| metadata.permissions());
    if permissions.is_some() {
        let previous = std::fs::read(&target).map_err(io)?;
        write_private(&backup_path(&target), &previous, permissions.as_ref()).map_err(io)?;
    }
    let mut tmp = target.as_os_str().to_owned();
    tmp.push(TMP_SUFFIX);
    let tmp = PathBuf::from(tmp);
    write_private(&tmp, text.as_bytes(), permissions.as_ref()).map_err(io)?;
    std::fs::rename(&tmp, &target).map_err(|error| {
        let _ = std::fs::remove_file(&tmp);
        io(error)
    })
}

#[cfg(test)]
#[path = "../tests/unit/provider_config_file_tests.rs"]
mod tests;
