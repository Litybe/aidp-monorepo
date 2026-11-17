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
pub fn import_all(
    database: &Arc<StateDb>,
    vault_root: &Path,
    state_dir: &Path,
) -> anyhow::Result<Vec<LegacyArchiveIssue>> {
    let mut failures = Vec::new();
    tracing::info!("legacy import: tickets");
    aidp_tickets::state_access::ready(vault_root).context("importing the legacy tickets")?;
    failures.extend(ticket_failures(database)?);
    let pipelines = vault_root.join(PIPELINES_DIR);
    tracing::info!("legacy import: runs (the first import of a large vault can take a while)");
    aidp_core::run::import_tree(database, &pipelines).context("importing the legacy runs")?;
    if let Some(report) = aidp_core::run::import_report(database, &pipelines)? {
        failures.extend(
            report
                .unreadable
                .into_iter()
                .map(|failure| issue(ArchiveCategory::Runs, failure.path, failure.error)),
        );
    }
    tracing::info!("legacy import: flows");
    crate::flows::import::import_vault(database, vault_root, state_dir)
        .context("importing the legacy flows")?;
    if let Some(report) = crate::flows::import::import_report(database, vault_root)? {
        if report.unreadable > 0 {
            failures.push(issue(
                ArchiveCategory::Flows,
                pipelines.display().to_string(),
                format!("{} flow state file(s) unreadable", report.unreadable),
            ));
        }
    }
    tracing::info!("legacy import: sessions");
    crate::session_db::import_directory(database, &state_dir.join(SESSIONS_DIR))
        .context("importing the legacy sessions")?;
    for path in crate::session_db::import_unreadable(database)?.unwrap_or_default() {
        failures.push(issue(
            ArchiveCategory::Sessions,
            path,
            "unreadable session record".to_string(),
        ));
    }
    tracing::info!("legacy import: dispatcher state");
    failures.extend(import_dispatcher(database, vault_root, state_dir)?);
    Ok(failures)
}

/// Compares the legacy ticket notes with the database; with `apply`, first imports the missing
/// ones and refreshes the ones only edited by hand. What stays is blocking for the tickets.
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
    issues.extend(pending(
        &outcome.refreshed,
        "edited after the import: --apply updates the database ticket before archiving",
    ));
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
