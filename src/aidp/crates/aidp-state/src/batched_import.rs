//! The frame of a one-time legacy import: marker, give-up after repeated failures, resumable
//! batches and the final report.

use crate::db::StateDb;
use crate::import_state;
use crate::meta::{meta_get, meta_set};
use crate::models::batched_import::BatchedImport;
use crate::models::import_batches::ImportBatches;
use rusqlite::Transaction;
use serde::de::DeserializeOwned;
use serde::Serialize;

const DELETE_META: &str = "DELETE FROM meta WHERE key = ?1";

/// Runs `pass` unless the import is recorded or given up, and records how it went.
pub fn run_import<T>(
    database: &StateDb,
    import: &BatchedImport<'_>,
    pass: impl FnOnce() -> anyhow::Result<Option<T>>,
) -> anyhow::Result<Option<T>> {
    let BatchedImport {
        label,
        marker,
        kind,
        source,
    } = *import;
    if database.read(|connection| Ok(meta_get(connection, marker)?.is_some()))? {
        return Ok(None);
    }
    if import_state::failure(database, kind)?.is_some() {
        tracing::debug!(source = %source.display(), "the legacy {label} import was given up; `aidp state import --retry` retries it");
        return Ok(None);
    }
    match pass() {
        Ok(outcome) => {
            import_state::note_success(database, kind)?;
            Ok(outcome)
        }
        Err(error) => {
            let text = format!("{error:#}");
            if import_state::note_failure(database, kind, &text, &[source.display().to_string()])? {
                tracing::warn!(source = %source.display(), "legacy {label} import given up: {text}");
            }
            Err(error)
        }
    }
}

/// The JSON document kept under the `meta` key; `None` when absent or unreadable.
pub fn read_document<T: DeserializeOwned>(
    database: &StateDb,
    key: &str,
) -> anyhow::Result<Option<T>> {
    let text = database.read(|connection| Ok(meta_get(connection, key)?))?;
    Ok(text.and_then(|text| {
        serde_json::from_str(&text)
            .inspect_err(
                |error| tracing::warn!(%error, key, "unreadable stored import document ignored"),
            )
            .ok()
    }))
}

/// Reads then writes `items` one transaction per batch, saving `progress` in each.
/// False when it stopped early.
pub fn write_batches<I, B, P: Serialize>(
    database: &StateDb,
    batches: &ImportBatches<'_>,
    items: &[I],
    progress: &mut P,
    mut read: impl FnMut(&[I], &mut P) -> B,
    mut write: impl FnMut(&Transaction<'_>, &[I], &B, &mut P) -> anyhow::Result<()>,
) -> anyhow::Result<bool> {
    for (index, batch) in items.chunks(batches.size.max(1)).enumerate() {
        if batches.stop_after.is_some_and(|limit| index >= limit) {
            return Ok(false);
        }
        let loaded = read(batch, progress);
        database.write(|transaction| {
            write(transaction, batch, &loaded, progress)?;
            let saved = serde_json::to_string(progress)?;
            Ok(meta_set(transaction, batches.progress_key, &saved)?)
        })?;
    }
    Ok(true)
}

/// Records the marker and the report and drops the progress; a no-op once marked.
pub fn finish_import<R: Serialize>(
    database: &StateDb,
    marker: &str,
    stamp: &str,
    report_key: &str,
    report: &R,
    progress_key: &str,
) -> anyhow::Result<()> {
    database.write(|transaction| {
        if meta_get(transaction, marker)?.is_some() {
            return Ok(());
        }
        meta_set(transaction, marker, stamp)?;
        meta_set(transaction, report_key, &serde_json::to_string(report)?)?;
        transaction.execute(DELETE_META, [progress_key])?;
        Ok(())
    })
}

#[cfg(test)]
#[path = "../tests/unit/batched_import_tests.rs"]
mod tests;
