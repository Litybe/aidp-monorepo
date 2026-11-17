//! One-time import of the legacy flow files into the state database. Never deletes or
//! modifies a legacy file.

use super::store::{is_active, Runtime};
use crate::models::constants::flow_sql::*;
use crate::models::JournalLine;
use crate::store::{read_json, read_jsonl};
use aidp_flows::FlowState;
use aidp_state::StateDb;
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
/// already did.
pub fn import_vault(
    database: &StateDb,
    vault_root: &Path,
    state_dir: &Path,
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
    let mut report = FlowImportReport::default();
    let locations = locations(vault_root);
    let now_ms = chrono::Utc::now().timestamp_millis();
    for batch in locations.chunks(FLOW_IMPORT_BATCH) {
        let found: Vec<LegacyFlow> = batch
            .iter()
            .filter_map(|(repo_dir, flow_dir)| load(repo_dir, flow_dir, &mut report))
            .collect();
        database.write(|transaction| {
            for flow in &found {
                let state = &flow.state;
                let updated_at = legacy_times
                    .get(&state.key)
                    .cloned()
                    .or_else(|| state.started_at.clone())
                    .unwrap_or_default();
                let service = state
                    .ticket
                    .get(TICKET_SERVICE)
                    .and_then(Value::as_str)
                    .or_else(|| super::ticket_snapshot::project_name(&state.ticket))
                    .map(str::to_string);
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
                        serde_json::to_string(state)?,
                        serde_json::to_string(&flow.runtime)?
                    ],
                )?;
                if inserted == 0 {
                    continue;
                }
                report.flows += 1;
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
                    report.journal_lines += 1;
                }
            }
            Ok(())
        })?;
    }
    database.write(|transaction| {
        let marked: Option<String> = transaction
            .query_row("SELECT value FROM meta WHERE key = ?1", [&marker], |row| {
                row.get(0)
            })
            .optional()?;
        if marked.is_some() {
            return Ok(());
        }
        transaction.execute(
            "INSERT OR REPLACE INTO meta (key, value) VALUES (?1, ?2)",
            [&marker, &chrono::Utc::now().to_rfc3339()],
        )?;
        transaction.execute(
            "INSERT OR REPLACE INTO meta (key, value) VALUES (?1, ?2)",
            [&report_key_of(vault_root), &serde_json::to_string(&report)?],
        )?;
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
