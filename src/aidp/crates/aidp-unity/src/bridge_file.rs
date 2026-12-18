//! Small file helpers shared by the test bridge and the compile bridge.

use crate::models::constants::bridge::{JSON_EXTENSION, TEMP_EXTENSION};
use serde::de::DeserializeOwned;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

/// A request id unique to the millisecond-resolution clock.
pub fn unique_id(prefix: &str) -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_nanos())
        .unwrap_or_default();
    format!("{prefix}{nanos}")
}

/// Writes `body` under a temporary name then renames it: the watcher never reads a partial file.
pub fn write_atomic(path: &Path, body: &str) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let temporary = path.with_extension(format!("{JSON_EXTENSION}.{TEMP_EXTENSION}"));
    std::fs::write(&temporary, body)?;
    std::fs::rename(&temporary, path)
}

/// The parsed file, or `None` when it is absent, unreadable or still being written.
pub fn read_json<T: DeserializeOwned>(path: &Path) -> Option<T> {
    let text = aidp_core::text::read_text_lenient(path).ok()?;
    serde_json::from_str(&text).ok()
}
