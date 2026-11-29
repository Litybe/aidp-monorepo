//! One-time import of the legacy flow files into the state database. Never deletes or
//! modifies a legacy file.

use super::store::{is_active, Runtime};
use crate::models::constants::flow_sql::*;
use crate::models::JournalLine;
use crate::store::{read_json, read_jsonl};
use crate::time::now_iso;
use aidp_flows::FlowState;
use aidp_state::{import_state, StateDb};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const TICKET_SERVICE: &str = "service";
/// Flows read and written per transaction by the import.
const FLOW_IMPORT_BATCH: usize = 50;

/// What an import brought in, kept in `meta` once the import ran.
#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct FlowImportReport {
    pub flows: usize,
    pub journal_lines: usize,
    pub unreadable: usize,
}

struct LegacyFlow {
    repo: String,
    state: FlowState,
    runtime: Runtime,
    journal: Vec<JournalLine>,
    reports: i64,
    documents: Vec<(String, String)>,
}

fn marker_of(vault_root: &Path) -> String {
    format!(
        "{META_FLOWS_IMPORTED_PREFIX}{}",
        aidp_state::vault_binding::normalize(vault_root).display()
    )
}

fn report_key_of(vault_root: &Path) -> String {
    format!(
        "{META_FLOWS_REPORT_PREFIX}{}",
        aidp_state::vault_binding::normalize(vault_root).display()
    )
}

/// The report stored when the flows of `vault_root` were imported, if any.
pub fn import_report(
    database: &StateDb,
    vault_root: &Path,
) -> anyhow::Result<Option<FlowImportReport>> {
    let key = report_key_of(vault_root);
    let text = database.read(|connection| {
        Ok(connection
            .query_row("SELECT value FROM meta WHERE key = ?1", [&key], |row| {
                row.get::<_, String>(0)
            })
            .optional()?)
    })?;
    Ok(text.and_then(|text| serde_json::from_str(&text).ok()))
}

/// Imports every `Pipelines/<repo>/<KEY>/flow/` of the vault once per database; `None` when it
/// already did (or was given up). A flow that cannot be read or written is counted as unreadable
/// and skipped, never failing its batch.
pub fn import_vault(
    database: &StateDb,
    vault_root: &Path,
    state_dir: &Path,
) -> anyhow::Result<Option<FlowImportReport>> {
    import_vault_in_batches(database, vault_root, state_dir, FLOW_IMPORT_BATCH, None)
}

/// [`import_vault`] with its batch size, stopping early after `stop_after` batches (a test of an
/// interrupted import). The report adds up every pass of a resumed import. An import failing the
/// same way several times in a row is given up until `aidp state import --retry`.
pub fn import_vault_in_batches(
    database: &StateDb,
    vault_root: &Path,
    state_dir: &Path,
    batch_size: usize,
    stop_after: Option<usize>,
) -> anyhow::Result<Option<FlowImportReport>> {
    if !vault_root.join(PIPELINES_DIR).is_dir() {
        return Ok(None);
    }
    let marker = marker_of(vault_root);
    let already = database.read(|connection| {
        Ok(connection
            .query_row("SELECT value FROM meta WHERE key = ?1", [&marker], |row| {
                row.get::<_, String>(0)
            })
            .optional()?
            .is_some())
    })?;
    if already {
        return Ok(None);
    }
    let kind = format!("{IMPORT_KIND_FLOWS}{}", marker_suffix(&marker));
    if import_state::failure(database, &kind)?.is_some() {
        tracing::debug!(
            "the legacy flow import was given up; `aidp state import --retry` retries it"
        );
        return Ok(None);
    }
    match import_pass(
        database, vault_root, state_dir, &marker, batch_size, stop_after,
    ) {
        Ok(report) => {
            import_state::note_success(database, &kind)?;
            Ok(report)
        }
        Err(error) => {
            let text = format!("{error:#}");
            let paths = [vault_root.join(PIPELINES_DIR).display().to_string()];
            if import_state::note_failure(database, &kind, &text, &paths)? {
                tracing::warn!("legacy flow import given up: {text}");
            }
            Err(error)
        }
    }
}

fn marker_suffix(marker: &str) -> &str {
    marker
        .strip_prefix(META_FLOWS_IMPORTED_PREFIX)
        .unwrap_or(marker)
}

fn import_pass(
    database: &StateDb,
    vault_root: &Path,
    state_dir: &Path,
    marker: &str,
    batch_size: usize,
    stop_after: Option<usize>,
) -> anyhow::Result<Option<FlowImportReport>> {
    let progress_key = format!("{META_FLOWS_PROGRESS_PREFIX}{}", marker_suffix(marker));
    let legacy_times: BTreeMap<String, String> = read_json(
        &state_dir.join(LEGACY_INDEX_DIR).join(LEGACY_INDEX_FILE),
        BTreeMap::<String, Value>::new(),
    )
    .into_iter()
    .filter_map(|(key, entry)| {
        let at = entry.get("updated_at")?.as_str()?.to_string();
        Some((key, at))
    })
    .collect();
    let earlier: FlowImportReport = database
        .read(|connection| {
            Ok(connection
                .query_row(
                    "SELECT value FROM meta WHERE key = ?1",
                    [&progress_key],
                    |row| row.get::<_, String>(0),
                )
                .optional()?)
        })?
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default();
    let mut report = FlowImportReport {
        unreadable: 0,
        ..earlier
    };
    let locations = locations(vault_root);
    let now_ms = chrono::Utc::now().timestamp_millis();
    for (index, batch) in locations.chunks(batch_size.max(1)).enumerate() {
        if stop_after.is_some_and(|limit| index >= limit) {
            return Ok(None);
        }
        let found: Vec<LegacyFlow> = batch
            .iter()
            .filter_map(|(repo_dir, flow_dir)| load(repo_dir, flow_dir, &mut report))
            .collect();
        database.write(|transaction| {
            for flow in &found {
                let state = &flow.state;
                let written = import_state::guarded(transaction, || {
                    write_flow(transaction, flow, &legacy_times, now_ms)
                })?;
                match written {
                    Ok(Some(lines)) => {
                        report.flows += 1;
                        report.journal_lines += lines;
                    }
                    Ok(None) => {}
                    Err(error) => {
                        tracing::warn!("flow {} not imported: {error}", state.key);
                        report.unreadable += 1;
                    }
                }
            }
            transaction.execute(
                "INSERT OR REPLACE INTO meta (key, value) VALUES (?1, ?2)",
                [&progress_key, &serde_json::to_string(&report)?],
            )?;
            Ok(())
        })?;
    }
    database.write(|transaction| {
        let marked: Option<String> = transaction
            .query_row("SELECT value FROM meta WHERE key = ?1", [marker], |row| {
                row.get(0)
            })
            .optional()?;
        if marked.is_some() {
            return Ok(());
        }
        transaction.execute(
            "INSERT OR REPLACE INTO meta (key, value) VALUES (?1, ?2)",
            [marker, &chrono::Utc::now().to_rfc3339()],
        )?;
        transaction.execute(
            "INSERT OR REPLACE INTO meta (key, value) VALUES (?1, ?2)",
            [&report_key_of(vault_root), &serde_json::to_string(&report)?],
        )?;
        transaction.execute("DELETE FROM meta WHERE key = ?1", [&progress_key])?;
        Ok(())
    })?;
    if report.flows > 0 || report.unreadable > 0 {
        tracing::info!(
            "imported {} legacy flow(s) and {} journal line(s) from {} ({} unreadable)",
            report.flows,
            report.journal_lines,
            vault_root.display(),
            report.unreadable
        );
    }
    Ok(Some(report))
}

/// Writes one legacy flow; `Some(journal lines written)`, or `None` when the flow was stored already.
fn write_flow(
    transaction: &rusqlite::Connection,
    flow: &LegacyFlow,
    legacy_times: &BTreeMap<String, String>,
    now_ms: i64,
) -> anyhow::Result<Option<usize>> {
    let state = &flow.state;
    let updated_at = legacy_times
        .get(&state.key)
        .cloned()
        .or_else(|| state.started_at.clone())
        .unwrap_or_else(now_iso);
    let service = state
        .ticket
        .get(TICKET_SERVICE)
        .and_then(Value::as_str)
        .or_else(|| super::ticket_snapshot::project_name(&state.ticket))
        .map(str::to_string);
    let split = super::store::split_state(state)?;
    let inserted = transaction.execute(
        INSERT_IMPORTED_FLOW,
        params![
            state.key,
            flow.repo,
            service,
            state.def.id,
            state.status.as_wire(),
            state.current,
            i64::from(is_active(state.status)),
            updated_at,
            flow.reports,
            split.hot,
            serde_json::to_string(&flow.runtime)?
        ],
    )?;
    if inserted == 0 {
        return Ok(None);
    }
    super::store::write_cold(transaction, &state.key, &split)?;
    for (name, text) in &flow.documents {
        transaction.execute(
            RECORD_LEGACY_DOCUMENT,
            params![LEGACY_KIND_FLOW, state.key, name, text, now_ms],
        )?;
    }
    for line in &flow.journal {
        transaction.execute(
            INSERT_JOURNAL,
            params![state.key, line.at, line.line, line.actor, line.id],
        )?;
    }
    Ok(Some(flow.journal.len()))
}

fn child_dirs(dir: &Path) -> Vec<PathBuf> {
    let mut children: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|entries| entries.flatten().map(|entry| entry.path()).collect())
        .unwrap_or_default();
    children.sort();
    children
}

fn name_of(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_default()
}

/// The `(repo folder, flow folder)` of every `Pipelines/<repo>/<KEY>/flow/` holding a state file.
fn locations(vault_root: &Path) -> Vec<(PathBuf, PathBuf)> {
    let mut found = Vec::new();
    for repo_dir in child_dirs(&vault_root.join(PIPELINES_DIR)) {
        for ticket_dir in child_dirs(&repo_dir) {
            let flow_dir = ticket_dir.join(FLOW_DIR);
            if flow_dir.join(LEGACY_STATE_FILE).is_file() {
                found.push((repo_dir.clone(), flow_dir));
            }
        }
    }
    found
}

/// Reads one flow folder; `None`, counted as unreadable, when its state file does not parse.
fn load(repo_dir: &Path, flow_dir: &Path, report: &mut FlowImportReport) -> Option<LegacyFlow> {
    let Some(state) = read_json::<Option<FlowState>>(&flow_dir.join(LEGACY_STATE_FILE), None)
    else {
        report.unreadable += 1;
        return None;
    };
    let documents = [LEGACY_STATE_FILE, LEGACY_RUNTIME_FILE]
        .into_iter()
        .filter_map(|name| {
            let text = aidp_core::text::read_text_lenient(flow_dir.join(name)).ok()?;
            Some((name.to_string(), text))
        })
        .collect();
    Some(LegacyFlow {
        documents,
        repo: name_of(repo_dir),
        runtime: read_json(&flow_dir.join(LEGACY_RUNTIME_FILE), Runtime::default()),
        journal: read_jsonl(&flow_dir.join(LEGACY_JOURNAL_FILE)),
        reports: last_report_number(&flow_dir.join(REPORTS_DIR)),
        state,
    })
}

fn last_report_number(dir: &Path) -> i64 {
    std::fs::read_dir(dir)
        .map(|entries| {
            entries
                .flatten()
                .filter_map(|entry| {
                    entry
                        .path()
                        .file_stem()
                        .and_then(|stem| stem.to_str())
                        .and_then(|stem| stem.parse::<i64>().ok())
                })
                .max()
                .unwrap_or(0)
        })
        .unwrap_or(0)
}
