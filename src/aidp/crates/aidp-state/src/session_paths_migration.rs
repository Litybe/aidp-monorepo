//! One-time rewrite of the session paths an earlier build stored in the verbatim (`\\?\C:\…`)
//! spelling to the plain one. Recorded by its own `meta` marker.

use crate::models::constants::plain_path::META_SESSION_PATHS_DONE;
use aidp_util::paths::{plain_path_str, to_forward_slashes};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior};
use serde_json::Value;

const SELECT_MARKER: &str = "SELECT value FROM meta WHERE key = ?1";
const UPSERT_META: &str = "INSERT INTO meta (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value";
const SELECT_SESSIONS: &str = "SELECT id, workspace_key, data FROM sessions";
const UPDATE_SESSION: &str = "UPDATE sessions SET workspace_key = ?2, data = ?3 WHERE id = ?1";
const FIELD_CWD: &str = "cwd";
const FIELD_WORKSPACE: &str = "workspace";
const FIELD_PATH: &str = "path";

/// Rewrites the verbatim session paths to their plain spelling, once per database.
/// Returns how many sessions changed (0 when the marker was already there).
pub fn migrate_session_paths(connection: &mut Connection) -> anyhow::Result<usize> {
    if marked(connection)? {
        return Ok(0);
    }
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    if marked(&transaction)? {
        return Ok(0);
    }
    let rows = {
        let mut statement = transaction.prepare(SELECT_SESSIONS)?;
        let rows = statement
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        rows
    };
    let mut changed = 0;
    for (id, key, data) in rows {
        let new_key = plain_key(&key);
        let new_data = plain_data(&data);
        if new_key == key && new_data.is_none() {
            continue;
        }
        transaction.execute(
            UPDATE_SESSION,
            rusqlite::params![id, new_key, new_data.unwrap_or(data)],
        )?;
        changed += 1;
    }
    transaction.execute(UPSERT_META, [META_SESSION_PATHS_DONE, "1"])?;
    transaction.commit()?;
    Ok(changed)
}

fn marked(connection: &Connection) -> anyhow::Result<bool> {
    Ok(connection
        .query_row(SELECT_MARKER, [META_SESSION_PATHS_DONE], |row| {
            row.get::<_, String>(0)
        })
        .optional()?
        .is_some())
}

/// A workspace key (a lowercase path with `/` separators) without its verbatim prefix.
fn plain_key(key: &str) -> String {
    to_forward_slashes(&plain_path_str(key))
}

/// The record JSON with `cwd` and `workspace.path` plain; `None` when nothing changed.
fn plain_data(data: &str) -> Option<String> {
    let mut record: Value = serde_json::from_str(data).ok()?;
    let mut changed = plain_field(record.get_mut(FIELD_CWD));
    changed |= plain_field(
        record
            .get_mut(FIELD_WORKSPACE)
            .and_then(|workspace| workspace.get_mut(FIELD_PATH)),
    );
    changed.then(|| record.to_string())
}

fn plain_field(field: Option<&mut Value>) -> bool {
    let Some(Value::String(text)) = field else {
        return false;
    };
    let plain = plain_path_str(text);
    let changed = plain != *text;
    *text = plain;
    changed
}

#[cfg(test)]
#[path = "../tests/unit/session_paths_migration_tests.rs"]
mod tests;
