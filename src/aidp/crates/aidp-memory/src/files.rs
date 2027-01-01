//! Writes to the `files` table and the modification time it stores.

use crate::error::Result;
use crate::models::stored_file::StoredFile;
use rusqlite::{params, Connection};
use std::fs::Metadata;
use std::time::UNIX_EPOCH;

const UPSERT_FILE: &str = "INSERT OR REPLACE INTO files (project, source, path, hash, mtime, size) VALUES (?1, ?2, ?3, ?4, ?5, ?6)";

pub(crate) fn upsert_file(
    connection: &Connection,
    project: &str,
    source: &str,
    path: &str,
    file: &StoredFile,
) -> Result<()> {
    connection.prepare_cached(UPSERT_FILE)?.execute(params![
        project, source, path, file.hash, file.mtime, file.size
    ])?;
    Ok(())
}

/// Modification time in whole seconds since the epoch; 0 when the platform gives none.
pub(crate) fn mtime_secs(metadata: &Metadata) -> i64 {
    metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |elapsed| elapsed.as_secs() as i64)
}
