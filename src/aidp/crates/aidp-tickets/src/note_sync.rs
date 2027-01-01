//! Compares the legacy `TODO/` notes with the database after the one-time import. The only
//! automatic action is inserting a note whose key the database lacks; a note never updates a row.

use crate::import::{legacy_notes, read_note, record_hash, ImportFailure, ImportReport};
use crate::models::constants::sql::{
    SELECT_IMPORTED_NOTE, SELECT_IMPORTED_NOTE_PATH, TICKET_EXISTS,
};
use crate::models::constants::state_keys::{
    LEGACY_BUDGET_STATS_FILE, LEGACY_COUNTER_FILE, LEGACY_DISPATCHER_FILE, LEGACY_EVENTS_FILE,
    LEGACY_GITHUB_SYNC_FILE, LEGACY_NOTE_EXTENSION, LEGACY_STATE_DIR, LEGACY_TICKET_BUDGET_FILE,
    LEGACY_TODO_DIR, META_IMPORT_REPORT,
};
use crate::models::note_issue::NoteIssue;
use crate::models::note_sync::NoteSync;
use crate::ticket_rows;
use aidp_state::db::StateDb;
use aidp_state::meta::{meta_get, meta_set};
use aidp_util::hash::sha256_hex;
use aidp_util::names::{CONFIG_YAML_FILE, ROUTING_FILE};
use anyhow::Context;
use rusqlite::{Connection, OptionalExtension};
use std::collections::BTreeMap;
use std::path::Path;

const REASON_EDITED: &str = "edited since the import: the database ticket was kept";
const REASON_UNRECORDED: &str = "the database already has this ticket and no import recorded this note: the database ticket was kept";

/// Compares every note of `<vault_root>/TODO` with the database. With `apply`, inserts the notes
/// whose key is absent. A note whose key exists is fine only when it is byte-identical to the note
/// recorded at import; anything else is a conflict, reported the same way with or without `apply`.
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
    let mut claimed: BTreeMap<String, String> = BTreeMap::new();
    for (path, archived) in legacy_notes(todo).0 {
        let shown = aidp_util::paths::plain_path_str(&path.display().to_string());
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
        let exists = transaction
            .query_row(TICKET_EXISTS, [&ticket.key], |row| row.get::<_, i64>(0))
            .optional()?
            .is_some();
        if !exists && !claimed.contains_key(&ticket.key) {
            if apply {
                ticket_rows::write_if_absent(transaction, &ticket, &body, &extra, archived)?;
                record_hash(transaction, &ticket.key, &path, &text, archived)?;
            }
            claimed.insert(ticket.key.clone(), shown.clone());
            outcome.imported.push(shown);
            continue;
        }
        let recorded: Option<(String, String)> = transaction
            .query_row(SELECT_IMPORTED_NOTE, [&shown], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })
            .optional()?;
        let reason = match recorded {
            Some((key, hash)) if key == ticket.key && hash == sha256_hex(&text) => continue,
            Some((key, _)) if key == ticket.key => REASON_EDITED.to_string(),
            _ => match claimed.get(&ticket.key) {
                Some(other) => duplicate_reason(other),
                None => other_path(transaction, &ticket.key, &shown)?.map_or_else(
                    || REASON_UNRECORDED.to_string(),
                    |other| duplicate_reason(&other),
                ),
            },
        };
        outcome.conflicts.push(NoteIssue {
            path: shown,
            key: Some(ticket.key),
            reason,
        });
    }
    if apply {
        refresh_report(transaction, outcome)?;
    }
    Ok(())
}

fn duplicate_reason(other: &str) -> String {
    format!("another note ({other}) holds the same key: the database ticket was kept")
}

fn other_path(transaction: &Connection, key: &str, shown: &str) -> anyhow::Result<Option<String>> {
    let recorded: Option<String> = transaction
        .query_row(SELECT_IMPORTED_NOTE_PATH, [key], |row| row.get(0))
        .optional()?;
    Ok(recorded.filter(|path| path != shown))
}

/// Rewrites the note failures of the stored import report to the ones still unreadable.
fn refresh_report(transaction: &Connection, outcome: &NoteSync) -> anyhow::Result<()> {
    let Some(text) = meta_get(transaction, META_IMPORT_REPORT)? else {
        return Ok(());
    };
    let Ok(mut report) = serde_json::from_str::<ImportReport>(&text) else {
        return Ok(());
    };
    report
        .failures
        .retain(|failure| !failure.path.ends_with(LEGACY_NOTE_EXTENSION));
    report
        .failures
        .extend(outcome.unreadable.iter().map(|issue| ImportFailure {
            path: issue.path.clone(),
            error: issue.reason.clone(),
        }));
    let stored = serde_json::to_value(&report)?.to_string();
    meta_set(transaction, META_IMPORT_REPORT, &stored)?;
    Ok(())
}

/// The files of `todo` the importer never reads (attachments, board notes, unknown state files), in
/// a stable order: they are archived with the folder but are not in the database.
pub fn unimported_files(todo: &Path) -> Vec<std::path::PathBuf> {
    let read: std::collections::BTreeSet<std::path::PathBuf> = crate::import::legacy_notes(todo)
        .0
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
    let known_root = [CONFIG_YAML_FILE, ROUTING_FILE];
    let mut found = Vec::new();
    let mut pending = vec![todo.to_path_buf()];
    while let Some(dir) = pending.pop() {
        for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let path = entry.path();
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_symlink() {
                continue;
            }
            if kind.is_dir() {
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

/// The stored report of the legacy import; one that does not decode is an error, not an empty one.
pub fn stored_report(database: &StateDb) -> anyhow::Result<Option<ImportReport>> {
    database
        .read(|connection| meta_get(connection, META_IMPORT_REPORT).map_err(Into::into))?
        .map(|text| serde_json::from_str(&text))
        .transpose()
        .context("the stored ticket import report cannot be read")
}

/// How many notes the stored import report could not read, for diagnostics.
pub fn unreadable_count(database: &StateDb) -> usize {
    stored_report(database)
        .ok()
        .flatten()
        .map_or(0, |report| report.failures.len())
}

#[cfg(test)]
#[path = "../tests/unit/note_sync_tests.rs"]
mod tests;
