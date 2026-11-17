//! One-time import of a legacy `<vault>/TODO/` tree into the state database.
//! Never deletes or modifies the legacy files.

use crate::ledger::{self, Event};
use crate::model::Ticket;
use crate::models::constants::sql::{
    COUNT_TICKETS, IMPORT_TICKET, RECORD_IMPORTED_NOTE, TICKET_EXISTS, UPSERT_META,
};
use crate::models::constants::state_keys::*;
use crate::note;
use crate::ticket_rows;
use rusqlite::{OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};

/// What an import found, stored under [`META_IMPORT_REPORT`].
#[derive(Debug, Default, Serialize)]
pub struct ImportReport {
    pub found: bool,
    pub tickets: usize,
    pub archived: usize,
    pub duplicates: usize,
    pub events: usize,
    pub bad_events: usize,
    pub files: Vec<String>,
    pub failures: Vec<ImportFailure>,
}

/// Shape of the legacy `counter.json`.
#[derive(Deserialize)]
struct LegacyCounter {
    last: u64,
}

/// A legacy file that could not be imported.
#[derive(Debug, Serialize)]
pub struct ImportFailure {
    pub path: String,
    pub error: String,
}

/// Imports the `TODO/` tree of `vault_root` and sets the `tickets_imported` marker. The caller
/// checked that the tree exists: nothing is recorded for a vault with none.
pub(crate) fn run(
    transaction: &Transaction,
    vault_root: &Path,
    config_dir: Option<&Path>,
) -> anyhow::Result<()> {
    let todo = vault_root.join(LEGACY_TODO_DIR);
    let mut report = ImportReport {
        found: todo.is_dir(),
        ..ImportReport::default()
    };
    if report.found {
        import_notes(transaction, &todo, &mut report)?;
        import_events(transaction, &todo, &mut report)?;
        import_documents(transaction, &todo, &mut report)?;
        if let Some(dir) = config_dir {
            copy_configs(&todo, dir, &mut report);
        }
        let total: i64 = transaction.query_row(COUNT_TICKETS, [], |row| row.get(0))?;
        tracing::info!(
            "imported the legacy ticket folder {}: {} ticket(s) in the database, {} unreadable note(s)",
            todo.display(),
            total,
            report.failures.len()
        );
    }
    transaction.execute(
        UPSERT_META,
        [META_IMPORT_REPORT, &serde_json::to_string(&report)?],
    )?;
    transaction.execute(
        UPSERT_META,
        [META_TICKETS_IMPORTED, &chrono::Utc::now().to_rfc3339()],
    )?;
    Ok(())
}

/// Every legacy ticket note of `todo` with whether it sits in an `archive/` folder, in a stable order.
pub(crate) fn legacy_notes(todo: &Path) -> Vec<(PathBuf, bool)> {
    let folders = service_folders(todo);
    let live = folders.iter().map(|folder| (folder.clone(), false));
    let archived = folders
        .iter()
        .map(|folder| (folder.join(LEGACY_ARCHIVE_DIR), true));
    live.chain(archived)
        .flat_map(|(folder, is_archived)| {
            notes_in(&folder)
                .into_iter()
                .map(move |path| (path, is_archived))
        })
        .collect()
}

/// SHA-256 of a note's text, as lowercase hex.
pub(crate) fn hash_text(text: &str) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(text.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn service_folders(todo: &Path) -> Vec<PathBuf> {
    let mut folders: Vec<PathBuf> = fs::read_dir(todo)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.metadata().is_ok_and(|meta| meta.is_dir()))
        .filter(|entry| {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            !name.starts_with('_') && !name.starts_with('.')
        })
        .map(|entry| entry.path())
        .collect();
    folders.sort();
    folders
}

fn notes_in(folder: &Path) -> Vec<PathBuf> {
    let mut notes: Vec<PathBuf> = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.metadata().is_ok_and(|meta| meta.is_file()))
        .filter(|entry| {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            name.ends_with(LEGACY_NOTE_EXTENSION) && !name.starts_with('_')
        })
        .map(|entry| entry.path())
        .collect();
    notes.sort();
    notes
}

fn import_notes(
    transaction: &Transaction,
    todo: &Path,
    report: &mut ImportReport,
) -> anyhow::Result<()> {
    for (path, is_archived) in legacy_notes(todo) {
        match read_note(&path) {
            Ok((ticket, body, extra, text)) => {
                let inserted = insert(transaction, &ticket, &body, &extra, is_archived)?;
                if !inserted {
                    report.duplicates += 1;
                    continue;
                }
                record_hash(transaction, &ticket.key, &path, &text, is_archived)?;
                if is_archived {
                    report.archived += 1;
                } else {
                    report.tickets += 1;
                }
            }
            Err(error) => {
                tracing::warn!("not importing {}: {error}", path.display());
                report.failures.push(ImportFailure {
                    path: path.display().to_string(),
                    error: format!("{error:#}"),
                });
            }
        }
    }
    Ok(())
}

/// Remembers the content of a note whose ticket row was inserted from it, by path.
pub(crate) fn record_hash(
    transaction: &rusqlite::Connection,
    key: &str,
    path: &Path,
    text: &str,
    archived: bool,
) -> anyhow::Result<()> {
    transaction.execute(
        RECORD_IMPORTED_NOTE,
        rusqlite::params![
            path.display().to_string(),
            key,
            hash_text(text),
            archived,
            chrono::Utc::now().timestamp_millis()
        ],
    )?;
    Ok(())
}

pub(crate) fn read_note(
    path: &Path,
) -> anyhow::Result<(Ticket, String, serde_yaml::Mapping, String)> {
    let text = fs::read_to_string(path)?;
    let parsed = note::parse(&text)?;
    Ok((parsed.ticket, parsed.body, parsed.extra, text))
}

fn insert(
    transaction: &Transaction,
    ticket: &Ticket,
    body: &str,
    extra: &serde_yaml::Mapping,
    archived: bool,
) -> anyhow::Result<bool> {
    let exists = transaction
        .query_row(TICKET_EXISTS, [&ticket.key], |row| row.get::<_, i64>(0))
        .optional()?
        .is_some();
    if exists {
        return Ok(false);
    }
    ticket_rows::write(transaction, IMPORT_TICKET, ticket, body, extra, archived)?;
    Ok(true)
}

fn import_events(
    transaction: &Transaction,
    todo: &Path,
    report: &mut ImportReport,
) -> anyhow::Result<()> {
    let file = todo.join(LEGACY_STATE_DIR).join(LEGACY_EVENTS_FILE);
    let Ok(handle) = fs::File::open(&file) else {
        return Ok(());
    };
    for line in BufReader::new(handle).lines().map_while(Result::ok) {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        match serde_json::from_str::<Event>(line) {
            Ok(event) => {
                ledger::insert(transaction, &event)?;
                report.events += 1;
            }
            Err(_) => report.bad_events += 1,
        }
    }
    report.files.push(file.display().to_string());
    Ok(())
}

fn import_documents(
    transaction: &Transaction,
    todo: &Path,
    report: &mut ImportReport,
) -> anyhow::Result<()> {
    let state = todo.join(LEGACY_STATE_DIR);
    let counter = state.join(LEGACY_COUNTER_FILE);
    if let Ok(text) = fs::read_to_string(&counter) {
        match serde_json::from_str::<LegacyCounter>(&text).ok() {
            Some(LegacyCounter { last }) => {
                transaction.execute(UPSERT_META, [META_COUNTER, &last.to_string()])?;
                report.files.push(counter.display().to_string());
            }
            None => report.failures.push(ImportFailure {
                path: counter.display().to_string(),
                error: "not a counter file".to_string(),
            }),
        }
    }
    for (file, key) in [
        (LEGACY_BUDGET_STATS_FILE, META_BUDGET_STATS),
        (LEGACY_TICKET_BUDGET_FILE, META_TICKET_CEILINGS),
        (LEGACY_GITHUB_SYNC_FILE, META_GITHUB_SYNC),
    ] {
        let path = state.join(file);
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        if serde_json::from_str::<serde_json::Value>(&text).is_ok() {
            transaction.execute(UPSERT_META, [key, text.as_str()])?;
            report.files.push(path.display().to_string());
        } else {
            report.failures.push(ImportFailure {
                path: path.display().to_string(),
                error: "not valid JSON".to_string(),
            });
        }
    }
    Ok(())
}

fn copy_configs(todo: &Path, config_dir: &Path, report: &mut ImportReport) {
    for name in [CONFIG_FILE, ROUTING_FILE] {
        let from = todo.join(name);
        let to = config_dir.join(name);
        if !from.is_file() || to.exists() {
            continue;
        }
        let copied = fs::create_dir_all(config_dir).and_then(|()| fs::copy(&from, &to));
        match copied {
            Ok(_) => report.files.push(from.display().to_string()),
            Err(error) => report.failures.push(ImportFailure {
                path: from.display().to_string(),
                error: error.to_string(),
            }),
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/import_tests.rs"]
mod tests;
