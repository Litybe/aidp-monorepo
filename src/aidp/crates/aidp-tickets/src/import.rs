//! One-time import of a legacy `<vault>/TODO/` tree into the state database.
//! Never deletes or modifies the legacy files.

use crate::ledger::{self, Event};
use crate::model::Ticket;
use crate::models::bad_fragment::BadFragment;
use crate::models::constants::sql::{
    COUNT_TICKETS, RECORD_IMPORTED_NOTE, SELECT_TICKET_ARCHIVED, SELECT_TICKET_REVISION,
    TICKET_EXISTS, UPSERT_META,
};
use crate::models::constants::state_keys::*;
use crate::note;
use crate::ticket_rows;
use rusqlite::{Connection, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::{BufRead, BufReader, ErrorKind};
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
    pub recovered_events: usize,
    pub bad_fragments: Vec<BadFragment>,
    pub files: Vec<String>,
    pub failures: Vec<ImportFailure>,
    /// Something could not be read: the import is not marked done and runs again.
    #[serde(skip)]
    incomplete: bool,
}

impl ImportReport {
    /// Records a read error; bad content (not UTF-8) is final, anything else is worth a retry.
    fn unreadable(&mut self, path: &Path, error: &std::io::Error) {
        tracing::warn!("cannot read {}: {error}", path.display());
        self.incomplete |= error.kind() != ErrorKind::InvalidData;
        self.failures.push(ImportFailure {
            path: path.display().to_string(),
            error: error.to_string(),
        });
    }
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
        let retry = crate::state_access::meta_get(transaction, META_IMPORT_REPORT)?.is_some();
        import_notes(transaction, &todo, &mut report)?;
        import_events(transaction, &todo, retry, &mut report)?;
        import_documents(transaction, &todo, retry, &mut report)?;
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
    if report.incomplete {
        return Ok(());
    }
    transaction.execute(
        UPSERT_META,
        [META_TICKETS_IMPORTED, &chrono::Utc::now().to_rfc3339()],
    )?;
    if report.found {
        mark_journal_repaired(transaction)?;
    }
    Ok(())
}

fn mark_journal_repaired(transaction: &Connection) -> anyhow::Result<()> {
    transaction.execute(
        UPSERT_META,
        [META_JOURNAL_REPAIRED, &chrono::Utc::now().to_rfc3339()],
    )?;
    Ok(())
}

/// Path of the legacy journal of `vault_root`.
pub(crate) fn journal_path(vault_root: &Path) -> PathBuf {
    vault_root
        .join(LEGACY_TODO_DIR)
        .join(LEGACY_STATE_DIR)
        .join(LEGACY_EVENTS_FILE)
}

/// One-time repair for a database imported before concatenated journal lines were decoded:
/// re-reads the legacy journal if it still exists, inserts the events the database lacks and
/// rewrites the event figures of the stored report. Records its own marker.
pub(crate) fn repair_journal(transaction: &Connection, vault_root: &Path) -> anyhow::Result<()> {
    let file = journal_path(vault_root);
    let outcome = match read_journal(transaction, &file, true) {
        Ok(Some(outcome)) => outcome,
        Ok(None) => return Ok(()),
        Err(error) if error.is::<std::io::Error>() => {
            tracing::warn!("cannot read the legacy journal {}: {error}", file.display());
            return Ok(());
        }
        Err(error) => return Err(error),
    };
    if let Some(text) = crate::state_access::meta_get(transaction, META_IMPORT_REPORT)? {
        if let Ok(mut report) = serde_json::from_str::<serde_json::Value>(&text) {
            let events = report["events"].as_u64().unwrap_or(0) + outcome.inserted as u64;
            report["events"] = events.into();
            report["repaired_events"] = outcome.inserted.into();
            report["recovered_events"] = outcome.recovered.into();
            report["bad_events"] = outcome.fragments.len().into();
            report["bad_fragments"] = serde_json::to_value(&outcome.fragments)?;
            transaction.execute(UPSERT_META, [META_IMPORT_REPORT, &report.to_string()])?;
        }
    }
    tracing::info!(
        "re-read the legacy journal {}: {} missing event(s) added, {} undecodable fragment(s)",
        file.display(),
        outcome.inserted,
        outcome.fragments.len()
    );
    mark_journal_repaired(transaction)
}

/// One-time recovery for a database whose version 9 migration dropped the recorded hashes.
/// A note gets its hash back only when it parses to exactly the row the import would have
/// written (same ticket, body, extra keys and archived flag) and the row still carries its import
/// revision. A row that differs in any way, or was written since, stays a conflict.
pub(crate) fn recover_hashes(transaction: &Connection, vault_root: &Path) -> anyhow::Result<()> {
    let mut recovered = 0usize;
    let mut claimed = std::collections::BTreeSet::new();
    for (path, archived) in legacy_notes(&vault_root.join(LEGACY_TODO_DIR)).0 {
        let Ok((ticket, body, extra, text)) = read_note(&path) else {
            continue;
        };
        if claimed.contains(&ticket.key)
            || !is_untouched(transaction, &ticket, &body, &extra, archived)?
        {
            continue;
        }
        claimed.insert(ticket.key.clone());
        record_hash(transaction, &ticket.key, &path, &text, archived)?;
        recovered += 1;
    }
    transaction.execute(
        UPSERT_META,
        [META_NOTE_HASHES_RECOVERED, &chrono::Utc::now().to_rfc3339()],
    )?;
    tracing::info!("recovered the import hash of {recovered} legacy note(s)");
    Ok(())
}

fn is_untouched(
    transaction: &Connection,
    ticket: &Ticket,
    body: &str,
    extra: &serde_yaml::Mapping,
    archived: bool,
) -> anyhow::Result<bool> {
    let revision: Option<i64> = transaction
        .query_row(SELECT_TICKET_REVISION, [&ticket.key], |row| row.get(0))
        .optional()?;
    if revision != Some(IMPORTED_REVISION) {
        return Ok(false);
    }
    let stored_archived: bool =
        transaction.query_row(SELECT_TICKET_ARCHIVED, [&ticket.key], |row| row.get(0))?;
    let Some((stored, stored_body, stored_extra)) = ticket_rows::fetch(transaction, &ticket.key)?
    else {
        return Ok(false);
    };
    Ok(stored_archived == archived
        && stored_body == body
        && stored_extra == *extra
        && serde_json::to_value(&stored)? == serde_json::to_value(ticket)?)
}

/// Every legacy ticket note of `todo` with whether it sits in an `archive/` folder, in a stable
/// order, and the folders that could not be listed.
#[expect(clippy::type_complexity, reason = "two lists returned to one caller")]
pub(crate) fn legacy_notes(todo: &Path) -> (Vec<(PathBuf, bool)>, Vec<(PathBuf, std::io::Error)>) {
    let mut failed = Vec::new();
    let folders = listed(todo, &mut failed, |name, meta| {
        meta.is_dir() && !name.starts_with('_') && !name.starts_with('.')
    });
    let live = folders.iter().map(|folder| (folder.clone(), false));
    let archived = folders
        .iter()
        .map(|folder| (folder.join(LEGACY_ARCHIVE_DIR), true));
    let mut notes = Vec::new();
    for (folder, is_archived) in live.chain(archived) {
        let found = listed(&folder, &mut failed, |name, meta| {
            meta.is_file() && name.ends_with(LEGACY_NOTE_EXTENSION) && !name.starts_with('_')
        });
        notes.extend(found.into_iter().map(|path| (path, is_archived)));
    }
    (notes, failed)
}

/// SHA-256 of a note's text, as lowercase hex.
pub(crate) fn hash_text(text: &str) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(text.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// The sorted entries of `folder` that `keep` accepts. Only a missing folder is empty.
fn listed(
    folder: &Path,
    failed: &mut Vec<(PathBuf, std::io::Error)>,
    keep: fn(&str, &fs::Metadata) -> bool,
) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut fail = |error: std::io::Error| {
        if error.kind() != ErrorKind::NotFound {
            failed.push((folder.to_path_buf(), error));
        }
    };
    match fs::read_dir(folder) {
        Ok(entries) => {
            for entry in entries {
                match entry.and_then(|entry| Ok((entry.metadata()?, entry))) {
                    Ok((meta, entry)) => {
                        if keep(&entry.file_name().to_string_lossy(), &meta) {
                            found.push(entry.path());
                        }
                    }
                    Err(error) => fail(error),
                }
            }
        }
        Err(error) => fail(error),
    }
    found.sort();
    found
}

fn import_notes(
    transaction: &Transaction,
    todo: &Path,
    report: &mut ImportReport,
) -> anyhow::Result<()> {
    let (notes, failed) = legacy_notes(todo);
    for (folder, error) in failed {
        report.unreadable(&folder, &error);
    }
    for (path, is_archived) in notes {
        match read_note(&path) {
            Ok((ticket, body, extra, text)) => {
                let written = aidp_state::import_state::guarded(transaction, || {
                    let inserted = insert(transaction, &ticket, &body, &extra, is_archived)?;
                    if inserted {
                        record_hash(transaction, &ticket.key, &path, &text, is_archived)?;
                    }
                    Ok(inserted)
                })?;
                match written {
                    Ok(false) => report.duplicates += 1,
                    Ok(true) if is_archived => report.archived += 1,
                    Ok(true) => report.tickets += 1,
                    Err(error) => {
                        tracing::warn!("not importing {}: {error}", path.display());
                        report.failures.push(ImportFailure {
                            path: path.display().to_string(),
                            error,
                        });
                    }
                }
            }
            Err(error) => match error.downcast_ref::<std::io::Error>() {
                Some(io) => report.unreadable(&path, io),
                None => {
                    tracing::warn!("not importing {}: {error}", path.display());
                    report.failures.push(ImportFailure {
                        path: path.display().to_string(),
                        error: format!("{error:#}"),
                    });
                }
            },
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
            aidp_state::plain_path_str(&path.display().to_string()),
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
    ticket_rows::write_if_absent(transaction, ticket, body, extra, archived)?;
    Ok(true)
}

fn import_events(
    transaction: &Transaction,
    todo: &Path,
    retry: bool,
    report: &mut ImportReport,
) -> anyhow::Result<()> {
    let file = todo.join(LEGACY_STATE_DIR).join(LEGACY_EVENTS_FILE);
    let outcome = match read_journal(transaction, &file, retry) {
        Ok(Some(outcome)) => outcome,
        Ok(None) => return Ok(()),
        Err(error) => {
            report.unreadable(&file, &error.downcast::<std::io::Error>()?);
            return Ok(());
        }
    };
    report.events += outcome.inserted;
    report.recovered_events += outcome.recovered;
    report.bad_events += outcome.fragments.len();
    report.bad_fragments.extend(outcome.fragments);
    report.files.push(file.display().to_string());
    Ok(())
}

/// What reading the legacy journal did.
struct JournalOutcome {
    inserted: usize,
    recovered: usize,
    fragments: Vec<BadFragment>,
}

/// What one journal line holds: its complete events and the undecodable rest, if any.
struct JournalLine {
    events: Vec<Event>,
    rest: Option<String>,
}

/// Decodes a line as a stream of JSON events: lines written by interleaved writers hold several.
fn parse_line(line: &str) -> JournalLine {
    let mut stream = serde_json::Deserializer::from_str(line).into_iter::<Event>();
    let mut events = Vec::new();
    let mut consumed = 0;
    while let Some(Ok(event)) = stream.next() {
        events.push(event);
        consumed = stream.byte_offset();
    }
    let rest = line[consumed..].trim();
    JournalLine {
        events,
        rest: (!rest.is_empty()).then(|| rest.to_string()),
    }
}

/// Reads the journal into `ticket_events`, `None` when there is none. With `skip_existing`
/// an event already in the table (same instant, key, transition, actor, reason, session) is kept
/// once.
fn read_journal(
    connection: &Connection,
    file: &Path,
    skip_existing: bool,
) -> anyhow::Result<Option<JournalOutcome>> {
    let handle = match fs::File::open(file) {
        Ok(handle) => handle,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    let mut outcome = JournalOutcome {
        inserted: 0,
        recovered: 0,
        fragments: Vec::new(),
    };
    for (index, raw) in BufReader::new(handle).split(b'\n').enumerate() {
        let raw = raw?;
        let text = String::from_utf8_lossy(&raw);
        let line = text.trim();
        if line.is_empty() {
            continue;
        }
        let parsed = parse_line(line);
        if parsed.rest.is_some() || parsed.events.len() > 1 {
            outcome.recovered += parsed.events.len();
        }
        for event in &parsed.events {
            let written = if skip_existing {
                ledger::insert_if_absent(connection, event)?
            } else {
                ledger::insert(connection, event)?;
                true
            };
            outcome.inserted += usize::from(written);
        }
        if let Some(rest) = parsed.rest {
            outcome.fragments.push(BadFragment {
                line: index + 1,
                text: rest,
            });
        }
    }
    Ok(Some(outcome))
}

fn import_documents(
    transaction: &Transaction,
    todo: &Path,
    retry: bool,
    report: &mut ImportReport,
) -> anyhow::Result<()> {
    let state = todo.join(LEGACY_STATE_DIR);
    let counter = state.join(LEGACY_COUNTER_FILE);
    let imported = |key: &str| -> anyhow::Result<bool> {
        Ok(retry && crate::state_access::meta_get(transaction, key)?.is_some())
    };
    let text = match imported(META_COUNTER)? {
        true => None,
        false => legacy_text(&counter, report),
    };
    if let Some(text) = text {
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
        if imported(key)? {
            continue;
        }
        let Some(text) = legacy_text(&path, report) else {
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

/// The text of a legacy state file, `None` when it is missing or (recorded) unreadable.
fn legacy_text(path: &Path, report: &mut ImportReport) -> Option<String> {
    match fs::read_to_string(path) {
        Ok(text) => Some(text),
        Err(error) if error.kind() == ErrorKind::NotFound => None,
        Err(error) => {
            report.unreadable(path, &error);
            None
        }
    }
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
