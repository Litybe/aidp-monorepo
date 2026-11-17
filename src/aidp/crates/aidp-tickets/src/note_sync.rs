//! Brings the legacy `TODO/` notes and the database back in line after the one-time import:
//! notes the import skipped or that appeared or changed since. Never deletes, and never
//! overwrites a ticket row the application changed after the import.

use crate::import::{hash_text, legacy_notes, read_note, record_hash};
use crate::models::constants::sql::{
    IMPORT_TICKET, SELECT_IMPORTED_NOTE_HASH, SELECT_TICKET_REVISION, UPSERT_META, UPSERT_TICKET,
};
use crate::models::constants::state_keys::{
    CONFIG_FILE, LEGACY_BUDGET_STATS_FILE, LEGACY_COUNTER_FILE, LEGACY_DISPATCHER_FILE,
    LEGACY_EVENTS_FILE, LEGACY_GITHUB_SYNC_FILE, LEGACY_STATE_DIR, LEGACY_TICKET_BUDGET_FILE,
    LEGACY_TODO_DIR, META_IMPORT_REPORT, META_TICKETS_IMPORTED, ROUTING_FILE,
};
use crate::models::note_issue::NoteIssue;
use crate::models::note_sync::NoteSync;
use crate::state_access::meta_get;
use crate::ticket_rows;
use aidp_state::StateDb;
use rusqlite::{Connection, OptionalExtension};
use std::path::Path;

/// Revision of a row no application write touched since the import.
const UNTOUCHED_REVISION: i64 = 1;
const NOTE_EXTENSION: &str = ".md";

/// Compares every note of `<vault_root>/TODO` with the database. With `apply`, imports the notes
/// whose ticket is absent and refreshes those whose ticket was not changed since the import;
/// whatever is left (unreadable notes, tickets changed on both sides) is reported.
pub fn sync(database: &StateDb, vault_root: &Path, apply: bool) -> anyhow::Result<NoteSync> {
    let todo = vault_root.join(LEGACY_TODO_DIR);
    let mut outcome = NoteSync::default();
    if !todo.is_dir() {
        return Ok(outcome);
    }
    if apply {
        database.write(|transaction| compare(transaction, &todo, true, &mut outcome))?;
    } else {
        database.read(|connection| compare(connection, &todo, false, &mut outcome))?;
    }
    Ok(outcome)
}

fn compare(
    transaction: &Connection,
    todo: &Path,
    apply: bool,
    outcome: &mut NoteSync,
) -> anyhow::Result<()> {
    {
        let imported_ms = imported_at_ms(transaction)?;
        for (path, archived) in legacy_notes(todo) {
            let shown = path.display().to_string();
            let (ticket, body, extra, text) = match read_note(&path) {
                Ok(note) => note,
                Err(error) => {
                    outcome.unreadable.push(NoteIssue {
                        path: shown,
                        key: None,
                        reason: format!("{error:#}"),
                    });
                    continue;
                }
            };
            let revision: Option<i64> = transaction
                .query_row(SELECT_TICKET_REVISION, [&ticket.key], |row| row.get(0))
                .optional()?;
            let Some(revision) = revision else {
                if apply {
                    ticket_rows::write(
                        transaction,
                        IMPORT_TICKET,
                        &ticket,
                        &body,
                        &extra,
                        archived,
                    )?;
                    record_hash(transaction, &ticket.key, &path, &text, archived)?;
                }
                outcome.imported.push(shown);
                continue;
            };
            let recorded: Option<String> = transaction
                .query_row(SELECT_IMPORTED_NOTE_HASH, [&ticket.key], |row| row.get(0))
                .optional()?;
            let changed = match recorded {
                Some(hash) => hash != hash_text(&text),
                None => modified_ms(&path) > imported_ms,
            };
            if !changed {
                continue;
            }
            if let Some((stored, stored_body, stored_extra)) =
                ticket_rows::fetch(transaction, &ticket.key)?
            {
                if stored == ticket && stored_body == body && stored_extra == extra {
                    if apply {
                        record_hash(transaction, &ticket.key, &path, &text, archived)?;
                    }
                    continue;
                }
            }
            if revision == UNTOUCHED_REVISION {
                if apply {
                    ticket_rows::write(
                        transaction,
                        UPSERT_TICKET,
                        &ticket,
                        &body,
                        &extra,
                        archived,
                    )?;
                    record_hash(transaction, &ticket.key, &path, &text, archived)?;
                }
                outcome.refreshed.push(shown);
            } else {
                outcome.conflicts.push(NoteIssue {
                    path: shown,
                    key: Some(ticket.key),
                    reason: "edited after the import while the database ticket changed too: the database copy was kept".to_string(),
                });
            }
        }
        if apply {
            refresh_report(transaction, outcome)?;
        }
        Ok(())
    }
}

fn imported_at_ms(transaction: &Connection) -> anyhow::Result<i64> {
    Ok(meta_get(transaction, META_TICKETS_IMPORTED)?
        .and_then(|text| chrono::DateTime::parse_from_rfc3339(&text).ok())
        .map_or(i64::MAX, |moment| moment.timestamp_millis()))
}

fn modified_ms(path: &Path) -> i64 {
    std::fs::metadata(path)
        .and_then(|meta| meta.modified())
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .and_then(|elapsed| i64::try_from(elapsed.as_millis()).ok())
        .unwrap_or_default()
}

/// Rewrites the note failures of the stored import report to the ones still unreadable.
fn refresh_report(transaction: &Connection, outcome: &NoteSync) -> anyhow::Result<()> {
    let Some(text) = meta_get(transaction, META_IMPORT_REPORT)? else {
        return Ok(());
    };
    let Ok(mut report) = serde_json::from_str::<serde_json::Value>(&text) else {
        return Ok(());
    };
    let mut failures: Vec<serde_json::Value> = report["failures"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter(|failure| {
            !failure["path"]
                .as_str()
                .is_some_and(|path| path.ends_with(NOTE_EXTENSION))
        })
        .collect();
    failures.extend(
        outcome
            .unreadable
            .iter()
            .map(|issue| serde_json::json!({ "path": issue.path, "error": issue.reason })),
    );
    report["failures"] = serde_json::Value::Array(failures);
    transaction.execute(UPSERT_META, [META_IMPORT_REPORT, &report.to_string()])?;
    Ok(())
}

/// The files of `todo` the importer never reads (attachments, board notes, unknown state files), in
/// a stable order: they are archived with the folder but are not in the database.
pub fn unimported_files(todo: &Path) -> Vec<std::path::PathBuf> {
    let read: std::collections::BTreeSet<std::path::PathBuf> = crate::import::legacy_notes(todo)
        .into_iter()
        .map(|(path, _)| path)
        .collect();
    let known_state = [
        LEGACY_EVENTS_FILE,
        LEGACY_COUNTER_FILE,
        LEGACY_BUDGET_STATS_FILE,
        LEGACY_TICKET_BUDGET_FILE,
        LEGACY_GITHUB_SYNC_FILE,
        LEGACY_DISPATCHER_FILE,
    ];
    let known_root = [CONFIG_FILE, ROUTING_FILE];
    let mut found = Vec::new();
    let mut pending = vec![todo.to_path_buf()];
    while let Some(dir) = pending.pop() {
        for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                pending.push(path);
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            let in_state = path
                .parent()
                .is_some_and(|parent| parent == todo.join(LEGACY_STATE_DIR));
            let at_root = path.parent() == Some(todo);
            let covered = read.contains(&path)
                || (in_state && known_state.contains(&name.as_str()))
                || (at_root && known_root.contains(&name.as_str()));
            if !covered {
                found.push(path);
            }
        }
    }
    found.sort();
    found
}

/// How many notes the stored import report could not read, for diagnostics.
pub fn unreadable_count(database: &StateDb) -> usize {
    database
        .read(|connection| meta_get(connection, META_IMPORT_REPORT).map_err(Into::into))
        .ok()
        .flatten()
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        .and_then(|report| report["failures"].as_array().map(Vec::len))
        .unwrap_or(0)
}

#[cfg(test)]
#[path = "../tests/unit/note_sync_tests.rs"]
mod tests;
