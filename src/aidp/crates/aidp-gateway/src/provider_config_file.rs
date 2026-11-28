//! `~/.aidp/config.json` as one JSON document: read as is, rewritten whole with a `.bak` of the
//! previous copy (secrets included, like the file), every key but the ones the caller replaces kept.

use std::path::{Path, PathBuf};

use aidp_agents::ProvidersConfig;
use serde_json::Value;

use crate::models::constants::provider_settings::{BACKUP_SUFFIX, MESSAGE_NO_HOME};
use crate::models::enums::{ApiStatus, ProviderSettingsFailure};
use crate::settings_routes::read_text;

const EMPTY_DOCUMENT: &str = "{}";

type Failure = ProviderSettingsFailure;

/// The config file of the user, `None` when there is no home directory.
pub fn config_file() -> Option<PathBuf> {
    aidp_core::vault::home_dir().map(|home| ProvidersConfig::config_path(&home))
}

/// [`config_file`], or the failure of a write that has nowhere to go.
pub fn require_config_file() -> Result<PathBuf, Failure> {
    config_file().ok_or_else(|| Failure::Api(ApiStatus::Config, MESSAGE_NO_HOME.to_string()))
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

/// Replaces `file` atomically with `document`, after copying the previous file to its `.bak`.
pub fn write_document(file: &Path, document: &Value) -> Result<(), Failure> {
    let io = |error: std::io::Error| Failure::Api(ApiStatus::Io, error.to_string());
    let mut text = serde_json::to_string_pretty(document)
        .map_err(|error| Failure::Api(ApiStatus::Internal, error.to_string()))?;
    text.push('\n');
    let permissions = std::fs::metadata(file)
        .ok()
        .map(|metadata| metadata.permissions());
    if permissions.is_some() {
        std::fs::copy(file, backup_path(file)).map_err(io)?;
    }
    crate::store::write_text(file, &text)
        .map_err(|error| Failure::Api(ApiStatus::Io, error.to_string()))?;
    if let Some(permissions) = permissions {
        std::fs::set_permissions(file, permissions).map_err(io)?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "../tests/unit/provider_config_file_tests.rs"]
mod tests;
