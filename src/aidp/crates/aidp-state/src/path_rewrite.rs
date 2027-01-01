//! The one walk over every stored path: path-keyed `meta` rows, note paths, run rows and their
//! cold launch data.

use crate::meta::meta_set;
use crate::models::constants::plain_path::PATH_KEYED_PREFIXES;
use crate::models::enums::rewrite_mode::RewriteMode;
use crate::models::rewritten_paths::RewrittenPaths;
use anyhow::Context;
use rusqlite::Connection;

const SELECT_KEYED: &str = "SELECT key, value FROM meta WHERE key LIKE ?1 ESCAPE '\\'";
const INSERT_KEYED: &str = "INSERT OR IGNORE INTO meta (key, value) VALUES (?1, ?2)";
const DELETE_KEYED: &str = "DELETE FROM meta WHERE key = ?1";
const SELECT_RUN_PATHS: &str =
    "SELECT run_id, run_dir, workspace_root, vault_root, data, native FROM runs";
const RESPELL_RUN_PATHS: &str = "UPDATE runs SET run_dir = ?2, workspace_root = ?3, vault_root = ?4, data = ?5, native = ?6 WHERE run_id = ?1";
const MOVE_RUN_PATHS: &str = "UPDATE runs SET run_dir = ?2, workspace_root = ?3, vault_root = ?4, data = ?5, native = ?6, revision = revision + 1 WHERE run_id = ?1";
const SELECT_RUN_COLD_PATHS: &str =
    "SELECT r.run_id, c.request, c.state FROM run_cold c JOIN runs r ON r.num = c.run";
const UPDATE_RUN_COLD_PATHS: &str = "UPDATE run_cold SET request = ?2, state = ?3 WHERE run = (SELECT num FROM runs WHERE run_id = ?1)";
const SELECT_NOTE_PATHS: &str = "SELECT path FROM ticket_imported_notes";
const RESPELL_NOTE_PATH: &str =
    "UPDATE OR IGNORE ticket_imported_notes SET path = ?2 WHERE path = ?1";
const DROP_NOTE_PATH: &str = "DELETE FROM ticket_imported_notes WHERE path = ?1";
const MOVE_NOTE_PATH: &str = "UPDATE ticket_imported_notes SET path = ?2 WHERE path = ?1";

type RunPathRow = (
    String,
    String,
    String,
    Option<String>,
    String,
    Option<String>,
);

/// A new spelling of a stored string, or `None` to leave it.
type Rewrite<'a> = dyn Fn(&str) -> Option<String> + 'a;

/// Applies `rewrite` to every stored path, inside the caller's transaction. The recorded vault
/// root is left to the caller.
pub fn rewrite_stored_paths(
    connection: &Connection,
    rewrite: &Rewrite<'_>,
    mode: RewriteMode,
) -> anyhow::Result<RewrittenPaths> {
    Ok(RewrittenPaths {
        markers: rewrite_keyed_markers(connection, rewrite, mode)?,
        runs: rewrite_runs(connection, rewrite, mode)?,
        notes: rewrite_note_paths(connection, rewrite, mode)?,
    })
}

/// The JSON text with every string value and object key rewritten; `None` when nothing changed
/// or the text is not JSON.
pub fn rewrite_json(text: &str, rewrite: &Rewrite<'_>) -> Option<String> {
    let mut value: serde_json::Value = serde_json::from_str(text).ok()?;
    rewrite_value(&mut value, rewrite).then(|| value.to_string())
}

fn rewrite_value(value: &mut serde_json::Value, rewrite: &Rewrite<'_>) -> bool {
    match value {
        serde_json::Value::String(text) => match rewrite(text) {
            Some(rewritten) => {
                *text = rewritten;
                true
            }
            None => false,
        },
        serde_json::Value::Array(items) => items.iter_mut().fold(false, |changed, item| {
            rewrite_value(item, rewrite) | changed
        }),
        serde_json::Value::Object(fields) => {
            let mut changed = false;
            let mut moved = serde_json::Map::new();
            for (name, mut item) in std::mem::take(fields) {
                changed |= rewrite_value(&mut item, rewrite);
                let name = match rewrite(&name) {
                    Some(renamed) => {
                        changed = true;
                        renamed
                    }
                    None => name,
                };
                moved.insert(name, item);
            }
            *fields = moved;
            changed
        }
        _ => false,
    }
}

/// The new key and value of one path-keyed row; `None` when the row stays as it is. A moved row
/// only follows its key, a respelled one may also change its value alone.
fn rewritten_marker(
    prefix: &str,
    key: &str,
    value: &str,
    rewrite: &Rewrite<'_>,
    mode: RewriteMode,
) -> Option<(String, String)> {
    let new_key = rewrite(key.strip_prefix(prefix)?).map(|path| format!("{prefix}{path}"));
    let new_value = match mode {
        RewriteMode::Respell => rewrite_json(value, rewrite),
        RewriteMode::Move => {
            new_key.as_ref()?;
            rewrite_json(value, rewrite).or_else(|| rewrite(value))
        }
    };
    if new_key.is_none() && new_value.is_none() {
        return None;
    }
    Some((
        new_key.unwrap_or_else(|| key.to_string()),
        new_value.unwrap_or_else(|| value.to_string()),
    ))
}

fn rewrite_keyed_markers(
    connection: &Connection,
    rewrite: &Rewrite<'_>,
    mode: RewriteMode,
) -> anyhow::Result<usize> {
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
            let Some((new_key, new_value)) = rewritten_marker(prefix, &key, &value, rewrite, mode)
            else {
                continue;
            };
            if new_key == key {
                meta_set(connection, &key, &new_value)?;
            } else {
                connection.execute(INSERT_KEYED, [&new_key, &new_value])?;
                connection.execute(DELETE_KEYED, [&key])?;
            }
            changed += 1;
        }
    }
    Ok(changed)
}

fn rewrite_note_paths(
    connection: &Connection,
    rewrite: &Rewrite<'_>,
    mode: RewriteMode,
) -> anyhow::Result<usize> {
    let paths = {
        let mut statement = connection.prepare(SELECT_NOTE_PATHS)?;
        let rows = statement
            .query_map([], |row| row.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        rows
    };
    let mut changed = 0;
    for path in paths {
        let Some(rewritten) = rewrite(&path) else {
            continue;
        };
        match mode {
            RewriteMode::Respell => {
                connection.execute(RESPELL_NOTE_PATH, [&path, &rewritten])?;
                connection.execute(DROP_NOTE_PATH, [&path])?;
            }
            RewriteMode::Move => {
                connection.execute(MOVE_NOTE_PATH, [&path, &rewritten])?;
            }
        }
        changed += 1;
    }
    Ok(changed)
}

fn rewrite_runs(
    connection: &Connection,
    rewrite: &Rewrite<'_>,
    mode: RewriteMode,
) -> anyhow::Result<usize> {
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
    let update = match mode {
        RewriteMode::Respell => RESPELL_RUN_PATHS,
        RewriteMode::Move => MOVE_RUN_PATHS,
    };
    let mut changed = 0;
    let mut counted = std::collections::HashSet::new();
    for (run_id, run_dir, workspace, vault, data, native) in rows {
        let new_dir = rewrite(&run_dir);
        let new_workspace = rewrite(&workspace);
        let new_vault = vault.as_deref().and_then(rewrite);
        let new_data = rewrite_json(&data, rewrite);
        let new_native = native
            .as_deref()
            .and_then(|text| rewrite_json(text, rewrite));
        if [&new_dir, &new_workspace, &new_vault, &new_data, &new_native]
            .iter()
            .all(|moved| moved.is_none())
        {
            continue;
        }
        connection
            .execute(
                update,
                rusqlite::params![
                    run_id,
                    new_dir.unwrap_or(run_dir),
                    new_workspace.unwrap_or(workspace),
                    new_vault.or(vault),
                    new_data.unwrap_or(data),
                    new_native.or(native),
                ],
            )
            .with_context(|| format!("rewriting the paths of run {run_id}"))?;
        counted.insert(run_id);
        changed += 1;
    }
    Ok(changed + rewrite_run_cold(connection, rewrite, &counted)?)
}

fn rewrite_run_cold(
    connection: &Connection,
    rewrite: &Rewrite<'_>,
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
        let new_request = rewrite_json(&request, rewrite);
        let new_state = rewrite_json(&state, rewrite);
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
