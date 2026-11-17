//! `aidp state rebind`: points a state database at a vault that moved or was renamed. Rewrites the
//! recorded vault root, the import markers keyed by vault path and the absolute paths stored in
//! the run rows; the tickets, flows and sessions hold no absolute path, so they are untouched.

use crate::models::constants::flow_sql::{META_FLOWS_IMPORTED_PREFIX, META_FLOWS_REPORT_PREFIX};
use crate::models::state_rebind_report::StateRebindReport;
use aidp_core::models::constants::run_sql::{META_RUNS_IMPORTED_PREFIX, META_RUNS_REPORT_PREFIX};
use aidp_state::StateDb;
use aidp_tickets::models::constants::state_keys::META_VAULT_ROOT;
use aidp_tickets::state_access::{meta_get, meta_set};
use anyhow::{bail, Context};
use rusqlite::Connection;
use std::path::Path;

const KEYED_PREFIXES: [&str; 4] = [
    META_RUNS_IMPORTED_PREFIX,
    META_RUNS_REPORT_PREFIX,
    META_FLOWS_IMPORTED_PREFIX,
    META_FLOWS_REPORT_PREFIX,
];
const VERBATIM_PREFIX: &str = "\\\\?\\";
const SELECT_RUN_PATHS: &str =
    "SELECT run_id, run_dir, workspace_root, vault_root, data, native FROM runs";
const UPDATE_RUN_PATHS: &str = "UPDATE runs SET run_dir = ?2, workspace_root = ?3, vault_root = ?4, data = ?5, native = ?6 WHERE run_id = ?1";

type RunPathRow = (
    String,
    String,
    String,
    Option<String>,
    String,
    Option<String>,
);

/// Re-points the database at `new_vault`, which must be an existing directory.
pub fn rebind(database: &StateDb, new_vault: &Path) -> anyhow::Result<StateRebindReport> {
    if !new_vault.is_dir() {
        bail!("{} is not an existing directory", new_vault.display());
    }
    let new_root = aidp_state::vault_binding::normalize(new_vault)
        .display()
        .to_string();
    database.write(|transaction| {
        let old_root = meta_get(transaction, META_VAULT_ROOT)?;
        let mut report = StateRebindReport {
            old_root: old_root.clone(),
            new_root: new_root.clone(),
            ..StateRebindReport::default()
        };
        meta_set(transaction, META_VAULT_ROOT, &new_root)?;
        let Some(old) = old_root.filter(|old| *old != new_root) else {
            return Ok(report);
        };
        report.markers_renamed = rename_markers(transaction, &old, &new_root)?;
        report.runs_rewritten = rewrite_runs(transaction, &old, &new_root)?;
        Ok(report)
    })
}

fn under(path: &str, root: &str) -> Option<String> {
    let rest = path.strip_prefix(root)?;
    (rest.is_empty() || rest.starts_with(['/', '\\'])).then(|| rest.to_string())
}

fn rename_markers(connection: &Connection, old: &str, new: &str) -> anyhow::Result<usize> {
    let mut renamed = 0;
    for prefix in KEYED_PREFIXES {
        let mut statement = connection.prepare("SELECT key, value FROM meta WHERE key LIKE ?1")?;
        let rows = statement
            .query_map([format!("{}%", prefix.replace('%', "\\%"))], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        for (key, value) in rows {
            let Some(tail) = key.strip_prefix(prefix).and_then(|path| under(path, old)) else {
                continue;
            };
            let value = value.replace(old, new);
            connection.execute(
                "INSERT OR IGNORE INTO meta (key, value) VALUES (?1, ?2)",
                [format!("{prefix}{new}{tail}"), value],
            )?;
            connection.execute("DELETE FROM meta WHERE key = ?1", [&key])?;
            renamed += 1;
        }
    }
    Ok(renamed)
}

fn plain(path: &str) -> &str {
    path.strip_prefix(VERBATIM_PREFIX).unwrap_or(path)
}

fn json_escaped(path: &str) -> String {
    path.replace('\\', "\\\\")
}

fn replace_everywhere(text: &str, pairs: &[(String, String)]) -> String {
    pairs
        .iter()
        .fold(text.to_string(), |text, (from, to)| text.replace(from, to))
}

fn rewrite_runs(connection: &Connection, old: &str, new: &str) -> anyhow::Result<usize> {
    let texts = [
        (old.to_string(), new.to_string()),
        (plain(old).to_string(), plain(new).to_string()),
    ];
    let in_json: Vec<(String, String)> = texts
        .iter()
        .map(|(from, to)| (json_escaped(from), json_escaped(to)))
        .collect();
    let rows: Vec<RunPathRow> = {
        let mut statement = connection.prepare(SELECT_RUN_PATHS)?;
        let rows = statement
            .query_map([], |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                    row.get(5)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        rows
    };
    let mut rewritten = 0;
    for (run_id, run_dir, workspace, vault, data, native) in rows {
        let touched = |text: &str| texts.iter().any(|(from, _)| under(text, from).is_some());
        let moves =
            touched(&run_dir) || touched(&workspace) || vault.as_deref().is_some_and(touched);
        if !moves {
            continue;
        }
        connection
            .execute(
                UPDATE_RUN_PATHS,
                rusqlite::params![
                    run_id,
                    replace_everywhere(&run_dir, &texts),
                    replace_everywhere(&workspace, &texts),
                    vault
                        .as_deref()
                        .map(|text| replace_everywhere(text, &texts)),
                    replace_everywhere(&data, &in_json),
                    native
                        .as_deref()
                        .map(|text| replace_everywhere(text, &in_json)),
                ],
            )
            .with_context(|| format!("rewriting the paths of run {run_id}"))?;
        rewritten += 1;
    }
    Ok(rewritten)
}

#[cfg(test)]
#[path = "../tests/unit/state_rebind_tests.rs"]
mod tests;
