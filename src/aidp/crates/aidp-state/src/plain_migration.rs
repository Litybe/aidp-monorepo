//! One-time rewrite of the stored paths an earlier build wrote in a verbatim (`\\?\C:\…`) or
//! malformed (`UNC\server\…`) spelling to the plain one, so they compare equal to what the
//! current build computes. Recorded by its own `meta` marker.

use crate::models::constants::plain_path::{
    META_PLAIN_PATHS_DONE, META_VAULT_ROOT, PATH_KEYED_PREFIXES,
};
use crate::plain_path::repair_stored_path;
use anyhow::Context;
use rusqlite::{Connection, OptionalExtension, TransactionBehavior};

const SELECT_MARKER: &str = "SELECT value FROM meta WHERE key = ?1";
const UPSERT_META: &str = "INSERT INTO meta (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value";
const SELECT_KEYED: &str = "SELECT key, value FROM meta WHERE key LIKE ?1 ESCAPE '\\'";
const SELECT_RUN_PATHS: &str =
    "SELECT run_id, run_dir, workspace_root, vault_root, data, native FROM runs";
const UPDATE_RUN_PATHS: &str = "UPDATE runs SET run_dir = ?2, workspace_root = ?3, vault_root = ?4, data = ?5, native = ?6 WHERE run_id = ?1";
const SELECT_RUN_COLD_PATHS: &str =
    "SELECT r.run_id, c.request, c.state FROM run_cold c JOIN runs r ON r.num = c.run";
const UPDATE_RUN_COLD_PATHS: &str = "UPDATE run_cold SET request = ?2, state = ?3 WHERE run = (SELECT num FROM runs WHERE run_id = ?1)";
const SELECT_NOTE_PATHS: &str = "SELECT path FROM ticket_imported_notes";
const MOVE_NOTE_PATH: &str = "UPDATE OR IGNORE ticket_imported_notes SET path = ?2 WHERE path = ?1";
const DROP_NOTE_PATH: &str = "DELETE FROM ticket_imported_notes WHERE path = ?1";

type RunPathRow = (
    String,
    String,
    String,
    Option<String>,
    String,
    Option<String>,
);

/// Rewrites every stored verbatim or malformed path to its plain spelling, once per database.
/// Returns how many stored values changed (0 when the marker was already there).
pub fn migrate_plain_paths(connection: &mut Connection) -> anyhow::Result<usize> {
    let done = connection
        .query_row(SELECT_MARKER, [META_PLAIN_PATHS_DONE], |row| {
            row.get::<_, String>(0)
        })
        .optional()?
        .is_some();
    if done {
        return Ok(0);
    }
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let already = transaction
        .query_row(SELECT_MARKER, [META_PLAIN_PATHS_DONE], |row| {
            row.get::<_, String>(0)
        })
        .optional()?
        .is_some();
    if already {
        return Ok(0);
    }
    let changed = rewrite_vault_root(&transaction)?
        + rewrite_keyed_markers(&transaction)?
        + rewrite_note_paths(&transaction)?
        + rewrite_runs(&transaction)?;
    transaction.execute(UPSERT_META, [META_PLAIN_PATHS_DONE, "1"])?;
    transaction.commit()?;
    Ok(changed)
}

fn rewrite_vault_root(connection: &Connection) -> anyhow::Result<usize> {
    let recorded: Option<String> = connection
        .query_row(SELECT_MARKER, [META_VAULT_ROOT], |row| row.get(0))
        .optional()?;
    let Some(recorded) = recorded else {
        return Ok(0);
    };
    let repaired = repair_stored_path(&recorded);
    if repaired == recorded {
        return Ok(0);
    }
    connection.execute(UPSERT_META, [META_VAULT_ROOT, repaired.as_str()])?;
    Ok(1)
}

fn rewrite_keyed_markers(connection: &Connection) -> anyhow::Result<usize> {
    let mut changed = 0;
    for prefix in PATH_KEYED_PREFIXES {
        let rows = {
            let mut statement = connection.prepare(SELECT_KEYED)?;
            let rows = statement
                .query_map([format!("{}%", prefix.replace('%', "\\%"))], |row| {
                    Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
                })?
                .collect::<Result<Vec<_>, _>>()?;
            rows
        };
        for (key, value) in rows {
            let Some(path) = key.strip_prefix(prefix) else {
                continue;
            };
            let new_key = format!("{prefix}{}", repair_stored_path(path));
            let new_value = repaired_json(&value).unwrap_or_else(|| value.clone());
            if new_key == key && new_value == value {
                continue;
            }
            if new_key == key {
                connection.execute(UPSERT_META, [&key, &new_value])?;
            } else {
                connection.execute(
                    "INSERT OR IGNORE INTO meta (key, value) VALUES (?1, ?2)",
                    [&new_key, &new_value],
                )?;
                connection.execute("DELETE FROM meta WHERE key = ?1", [&key])?;
            }
            changed += 1;
        }
    }
    Ok(changed)
}

fn rewrite_note_paths(connection: &Connection) -> anyhow::Result<usize> {
    let paths = {
        let mut statement = connection.prepare(SELECT_NOTE_PATHS)?;
        let rows = statement
            .query_map([], |row| row.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        rows
    };
    let mut changed = 0;
    for path in paths {
        let repaired = repair_stored_path(&path);
        if repaired == path {
            continue;
        }
        connection.execute(MOVE_NOTE_PATH, [&path, &repaired])?;
        connection.execute(DROP_NOTE_PATH, [&path])?;
        changed += 1;
    }
    Ok(changed)
}

fn rewrite_runs(connection: &Connection) -> anyhow::Result<usize> {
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
    let mut changed = 0;
    let mut counted = std::collections::HashSet::new();
    for (run_id, run_dir, workspace, vault, data, native) in rows {
        let new_dir = repair_stored_path(&run_dir);
        let new_workspace = repair_stored_path(&workspace);
        let new_vault = vault.as_deref().map(repair_stored_path);
        let new_data = repaired_json(&data).unwrap_or_else(|| data.clone());
        let new_native = native
            .as_deref()
            .map(|text| repaired_json(text).unwrap_or_else(|| text.to_string()));
        if new_dir == run_dir
            && new_workspace == workspace
            && new_vault == vault
            && new_data == data
            && new_native == native
        {
            continue;
        }
        connection
            .execute(
                UPDATE_RUN_PATHS,
                rusqlite::params![
                    run_id,
                    new_dir,
                    new_workspace,
                    new_vault,
                    new_data,
                    new_native
                ],
            )
            .with_context(|| format!("rewriting the paths of run {run_id}"))?;
        counted.insert(run_id);
        changed += 1;
    }
    changed += rewrite_run_cold(connection, &counted)?;
    Ok(changed)
}

fn rewrite_run_cold(
    connection: &Connection,
    counted: &std::collections::HashSet<String>,
) -> anyhow::Result<usize> {
    let rows: Vec<(String, String, String)> = {
        let mut statement = connection.prepare(SELECT_RUN_COLD_PATHS)?;
        let rows = statement
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
            .collect::<Result<Vec<_>, _>>()?;
        rows
    };
    let mut changed = 0;
    for (run_id, request, state) in rows {
        let new_request = repaired_json(&request);
        let new_state = repaired_json(&state);
        if new_request.is_none() && new_state.is_none() {
            continue;
        }
        connection.execute(
            UPDATE_RUN_COLD_PATHS,
            rusqlite::params![
                run_id,
                new_request.unwrap_or(request),
                new_state.unwrap_or(state)
            ],
        )?;
        if !counted.contains(&run_id) {
            changed += 1;
        }
    }
    Ok(changed)
}

/// The JSON text with every string value (and object key) respelled plain; `None` when nothing
/// changed or the text is not JSON.
fn repaired_json(text: &str) -> Option<String> {
    let mut value: serde_json::Value = serde_json::from_str(text).ok()?;
    repair_value(&mut value).then(|| value.to_string())
}

fn repair_value(value: &mut serde_json::Value) -> bool {
    match value {
        serde_json::Value::String(text) => {
            let repaired = repair_stored_path(text);
            let changed = repaired != *text;
            *text = repaired;
            changed
        }
        serde_json::Value::Array(items) => items
            .iter_mut()
            .fold(false, |changed, item| repair_value(item) | changed),
        serde_json::Value::Object(fields) => {
            let mut changed = false;
            let mut moved = serde_json::Map::new();
            for (name, mut item) in std::mem::take(fields) {
                changed |= repair_value(&mut item);
                let repaired = repair_stored_path(&name);
                changed |= repaired != name;
                moved.insert(repaired, item);
            }
            *fields = moved;
            changed
        }
        _ => false,
    }
}

#[cfg(test)]
#[path = "../tests/unit/plain_migration_tests.rs"]
mod tests;
