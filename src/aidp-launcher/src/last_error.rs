use crate::config::{updates_dir, Config};
use aidp_api_types::models::constants::update_package::LAST_ERROR_FILE;
use aidp_api_types::models::update_last_error::UpdateLastError;
use std::path::Path;

/// Replaces `last-error.json` of `updates`; a failed write is not reported.
pub(crate) fn write_last_error(updates: &Path, version: &str, error: &str) {
    if let Ok(text) = serde_json::to_string_pretty(&UpdateLastError {
        version: version.into(),
        error: error.into(),
    }) {
        let _ = std::fs::write(updates.join(LAST_ERROR_FILE), text);
    }
}

/// Adds `note` to the `error` of `last-error.json` (created, version `?`, when missing).
pub fn append_last_error(cfg: &Config, note: &str) {
    let updates = updates_dir(cfg);
    let _ = std::fs::create_dir_all(&updates);
    let previous = std::fs::read_to_string(updates.join(LAST_ERROR_FILE))
        .ok()
        .and_then(|t| {
            serde_json::from_str::<serde_json::Value>(t.trim_start_matches('\u{feff}')).ok()
        });
    let field = |key: &str| {
        previous
            .as_ref()
            .and_then(|v| v.get(key)?.as_str())
            .map(str::to_owned)
    };
    let version = field("version").unwrap_or_else(|| "?".into());
    let error = match field("error") {
        Some(e) => format!("{e} ; {note}"),
        None => note.to_owned(),
    };
    write_last_error(&updates, &version, &error);
}
