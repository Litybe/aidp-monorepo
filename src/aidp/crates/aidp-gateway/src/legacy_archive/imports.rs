//! Runs every one-time importer whose marker is missing and gathers the failures they report.

use crate::models::constants::flow_sql::PIPELINES_DIR;
use crate::models::constants::legacy_archive::*;
use crate::models::enums::ArchiveCategory;
use crate::models::LegacyArchiveIssue;
use aidp_state::StateDb;
use aidp_tickets::models::constants::state_keys::LEGACY_STATE_DIR;
use anyhow::Context;
use rusqlite::OptionalExtension;
use std::path::Path;
use std::sync::Arc;

const DATABASE_MISSING: &str = "no state database in";

/// Opens the database of `state_dir`, binds the vault to it and imports every legacy source once.
pub fn ensure_imported(
    vault_root: &Path,
    state_dir: &Path,
    apply: bool,
) -> anyhow::Result<(Arc<StateDb>, Vec<LegacyArchiveIssue>)> {
    let file = aidp_state::db_path(state_dir);
    anyhow::ensure!(
        file.is_file(),
        "{DATABASE_MISSING} {}: pass --state-dir (or set AIDP_GATEWAY_DIR) to the directory of the daemon, or start the daemon once",
        state_dir.display()
    );
    let database = StateDb::shared(&file)?;
    aidp_state::bind_vault(vault_root, database.clone());
    let outcome = import_all(&database, vault_root, state_dir)
        .and_then(|failures| Ok([failures, note_issues(&database, vault_root, apply)?].concat()));
    aidp_state::unbind_vault(vault_root);
    if let Err(error) = crate::pixellab_usage::backfill_runs(&database) {
        tracing::warn!(%error, "Pixellab usage not backfilled");
    }
    Ok((database, outcome?))
}

/// Runs every one-time importer (tickets, runs, flows, sessions, dispatcher state) whose marker is
/// missing, in order, and returns what could not be imported. The vault must be bound to `database`.
/// Each importer runs on its own: one that fails is reported as an issue of its category and the
/// others still run.
pub fn import_all(
    database: &Arc<StateDb>,
    vault_root: &Path,
    state_dir: &Path,
) -> anyhow::Result<Vec<LegacyArchiveIssue>> {
    let mut failures = Vec::new();
    let pipelines = vault_root.join(PIPELINES_DIR);
    tracing::info!("legacy import: tickets");
    step(
        &mut failures,
        ArchiveCategory::Todo,
        vault_root.join(TODO_DIR),
        || {
            aidp_tickets::state_access::ready(vault_root)
                .context("importing the legacy tickets")?;
            ticket_failures(database)
        },
    );
    tracing::info!("legacy import: runs (the first import of a large vault can take a while)");
    step(
        &mut failures,
        ArchiveCategory::Runs,
        pipelines.clone(),
        || {
            aidp_core::run::import_tree(database, &pipelines)
                .context("importing the legacy runs")?;
            Ok(run_failures(database, &pipelines)?)
        },
    );
    tracing::info!("legacy import: flows");
    step(
        &mut failures,
        ArchiveCategory::Flows,
        pipelines.clone(),
        || {
            crate::flows::import::import_vault(database, vault_root, state_dir)
                .context("importing the legacy flows")?;
            let mut found = Vec::new();
            if let Some(report) = crate::flows::import::import_report(database, vault_root)? {
                if report.unreadable > 0 {
                    found.push(issue(
                        ArchiveCategory::Flows,
                        pipelines.display().to_string(),
                        format!("{} flow state file(s) unreadable", report.unreadable),
                    ));
                }
            }
            Ok(found)
        },
    );
    tracing::info!("legacy import: sessions");
    let sessions = state_dir.join(SESSIONS_DIR);
    step(
        &mut failures,
        ArchiveCategory::Sessions,
        sessions.clone(),
        || {
            crate::session_db::import_directory(database, &sessions)
                .context("importing the legacy sessions")?;
            Ok(crate::session_db::import_unreadable(database)?
                .unwrap_or_default()
                .into_iter()
                .map(|path| {
                    issue(
                        ArchiveCategory::Sessions,
                        path,
                        "unreadable session record".to_string(),
                    )
                })
                .collect())
        },
    );
    tracing::info!("legacy import: dispatcher state");
    step(
        &mut failures,
        ArchiveCategory::Dispatcher,
        state_dir.join(DISPATCHER_FILE),
        || import_dispatcher(database, vault_root, state_dir),
    );
    for given_up in aidp_state::import_state::failures(database)? {
        failures.push(issue(
            category_of(&given_up.kind),
            given_up.paths.first().cloned().unwrap_or_default(),
            format!(
                "import given up after {} identical failures ({}): run `aidp state import --retry`",
                given_up.attempts, given_up.error
            ),
        ));
    }
    Ok(failures)
}

/// Runs one importer; its issues are kept, its error becomes one issue of `category`.
fn step(
    failures: &mut Vec<LegacyArchiveIssue>,
    category: ArchiveCategory,
    path: std::path::PathBuf,
    importer: impl FnOnce() -> anyhow::Result<Vec<LegacyArchiveIssue>>,
) {
    match importer() {
        Ok(found) => failures.extend(found),
        Err(error) => failures.push(issue(
            category,
            path.display().to_string(),
            format!("{error:#}"),
        )),
    }
}

fn category_of(kind: &str) -> ArchiveCategory {
    if kind.starts_with("runs") {
        ArchiveCategory::Runs
    } else if kind.starts_with("flows") {
        ArchiveCategory::Flows
    } else if kind.starts_with("sessions") {
        ArchiveCategory::Sessions
    } else {
        ArchiveCategory::Todo
    }
}

fn run_failures(database: &StateDb, pipelines: &Path) -> anyhow::Result<Vec<LegacyArchiveIssue>> {
    Ok(aidp_core::run::import_report(database, pipelines)?
        .map(|report| {
            report
                .unreadable
                .into_iter()
                .map(|failure| issue(ArchiveCategory::Runs, failure.path, failure.error))
                .collect()
        })
        .unwrap_or_default())
}

/// Compares the legacy ticket notes with the database; with `apply`, first imports the missing
/// ones. A note never updates a database ticket; every other difference blocks the tickets.
fn note_issues(
    database: &StateDb,
    vault_root: &Path,
    apply: bool,
) -> anyhow::Result<Vec<LegacyArchiveIssue>> {
    let outcome = aidp_tickets::note_sync::sync(database, vault_root, apply)
        .context("comparing the legacy ticket notes with the database")?;
    let pending = |paths: &[String], reason: &str| -> Vec<LegacyArchiveIssue> {
        if apply {
            return Vec::new();
        }
        paths
            .iter()
            .map(|path| issue(ArchiveCategory::Todo, path.clone(), reason.to_string()))
            .collect()
    };
    let mut issues = pending(
        &outcome.imported,
        "not in the database yet: --apply imports it before archiving",
    );
    issues.extend(
        outcome
            .conflicts
            .into_iter()
            .chain(outcome.unreadable)
            .map(|note| issue(ArchiveCategory::Todo, note.path, note.reason)),
    );
    Ok(issues)
}

fn issue(category: ArchiveCategory, path: String, reason: String) -> LegacyArchiveIssue {
    LegacyArchiveIssue {
        category,
        path,
        reason,
    }
}

fn meta_value(database: &StateDb, key: &str) -> anyhow::Result<Option<String>> {
    database.read(|connection| {
        Ok(connection
            .query_row("SELECT value FROM meta WHERE key = ?1", [key], |row| {
                row.get::<_, String>(0)
            })
            .optional()?)
    })
}

fn ticket_failures(database: &StateDb) -> anyhow::Result<Vec<LegacyArchiveIssue>> {
    let Some(text) = meta_value(database, META_TICKETS_REPORT)? else {
        return Ok(Vec::new());
    };
    let report: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
    let failures = report["failures"].as_array().cloned().unwrap_or_default();
    Ok(failures
        .iter()
        .map(|failure| {
            issue(
                ArchiveCategory::Todo,
                failure["path"].as_str().unwrap_or_default().to_string(),
                failure["error"].as_str().unwrap_or_default().to_string(),
            )
        })
        .collect())
}

fn import_dispatcher(
    database: &StateDb,
    vault_root: &Path,
    state_dir: &Path,
) -> anyhow::Result<Vec<LegacyArchiveIssue>> {
    if meta_value(database, META_DISPATCHER_STATE)?.is_some() {
        return Ok(Vec::new());
    }
    let candidates = [
        (state_dir.join(DISPATCHER_FILE), ArchiveCategory::Dispatcher),
        (
            vault_root
                .join(TODO_DIR)
                .join(LEGACY_STATE_DIR)
                .join(DISPATCHER_FILE),
            ArchiveCategory::Todo,
        ),
    ];
    let mut failures = Vec::new();
    for (file, category) in candidates {
        if !file.is_file() {
            continue;
        }
        let text = aidp_core::text::read_text_lenient(&file).unwrap_or_default();
        if serde_json::from_str::<serde_json::Value>(&text).is_err() {
            failures.push(issue(
                category,
                file.display().to_string(),
                "not valid JSON".to_string(),
            ));
            continue;
        }
        database.write(|transaction| {
            transaction.execute(
                "INSERT OR IGNORE INTO meta (key, value) VALUES (?1, ?2)",
                [META_DISPATCHER_STATE, text.as_str()],
            )?;
            Ok(())
        })?;
        return Ok(failures);
    }
    Ok(failures)
}
