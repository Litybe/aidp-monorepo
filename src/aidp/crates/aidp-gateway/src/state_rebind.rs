//! `aidp state rebind`: points a state database at a vault that moved or was renamed. Rewrites the
//! recorded vault root, the import markers keyed by vault path and the absolute paths stored in
//! the run rows and the recorded legacy note paths. A stored value is rewritten once, and only when it
//! is the old root or lies under it at a path-component boundary; JSON documents are parsed and their
//! string values rewritten. Everything runs in one transaction.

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
const UPDATE_RUN_PATHS: &str = "UPDATE runs SET run_dir = ?2, workspace_root = ?3, vault_root = ?4, data = ?5, native = ?6, revision = revision + 1 WHERE run_id = ?1";
const SELECT_NOTE_PATHS: &str = "SELECT path FROM ticket_imported_notes";
const UPDATE_NOTE_PATH: &str = "UPDATE ticket_imported_notes SET path = ?2 WHERE path = ?1";
const SELECT_MARKERS: &str = "SELECT key, value FROM meta WHERE key LIKE ?1 ESCAPE '\\'";

type RunPathRow = (
    String,
    String,
    String,
    Option<String>,
    String,
    Option<String>,
);

/// Re-points the database at `new_vault`, which must be an existing directory. The caller holds the
/// daemon lock; everything is rewritten in one transaction.
pub fn rebind(database: &StateDb, new_vault: &Path) -> anyhow::Result<StateRebindReport> {
    if !new_vault.is_dir() {
        bail!("{} is not an existing directory", new_vault.display());
    }
    let new_root = aidp_state::vault_binding::normalize(new_vault)
        .display()
        .to_string();
    database.write(|transaction| rebind_to(transaction, &new_root))
}

/// The rewrite itself, inside the caller's transaction.
pub(crate) fn rebind_to(
    transaction: &Connection,
    new_root: &str,
) -> anyhow::Result<StateRebindReport> {
    let new_root = trim_separators(new_root);
    let old_root = meta_get(transaction, META_VAULT_ROOT)?;
    let mut report = StateRebindReport {
        old_root: old_root.clone(),
        new_root: new_root.clone(),
        ..StateRebindReport::default()
    };
    meta_set(transaction, META_VAULT_ROOT, &new_root)?;
    let Some(old) = old_root
        .map(|old| trim_separators(&old))
        .filter(|old| *old != new_root && !old.is_empty())
    else {
        return Ok(report);
    };
    let mapping = Mapping::new(&old, &new_root);
    report.markers_renamed = rename_markers(transaction, &mapping)?;
    report.runs_rewritten = rewrite_runs(transaction, &mapping)?;
    report.notes_rewritten = rewrite_note_paths(transaction, &mapping)?;
    Ok(report)
}

fn trim_separators(path: &str) -> String {
    let trimmed = path.trim_end_matches(['/', '\\']);
    if trimmed.is_empty() {
        path.to_string()
    } else {
        trimmed.to_string()
    }
}

fn plain(path: &str) -> &str {
    path.strip_prefix(VERBATIM_PREFIX).unwrap_or(path)
}

fn has_drive(path: &str) -> bool {
    let bytes = path.as_bytes();
    bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
}

fn is_unc(path: &str) -> bool {
    path.starts_with("\\\\") || path.starts_with("//")
}

fn is_windows_style(path: &str) -> bool {
    has_drive(path) || is_unc(path)
}

fn is_separator(character: char) -> bool {
    character == '/' || character == '\\'
}

/// The text after `root` when `path` is `root` itself or lies under it at a component boundary.
/// When either side is a drive or UNC path, case and the separator kind are ignored.
fn under<'a>(path: &'a str, root: &str) -> Option<&'a str> {
    let windows = is_windows_style(root) || is_windows_style(path);
    let mut candidate = path.char_indices();
    for expected in root.chars() {
        let (_, found) = candidate.next()?;
        let same = if windows {
            (is_separator(expected) && is_separator(found))
                || expected.to_lowercase().eq(found.to_lowercase())
        } else {
            expected == found
        };
        if !same {
            return None;
        }
    }
    let rest = candidate.next().map_or("", |(index, _)| &path[index..]);
    let boundary = rest.chars().next().is_none_or(|first| {
        if windows {
            is_separator(first)
        } else {
            first == '/'
        }
    });
    boundary.then_some(rest)
}

/// The old root and its new location, in the verbatim and the plain spelling.
struct Mapping {
    pairs: Vec<(String, String)>,
}

impl Mapping {
    fn new(old: &str, new: &str) -> Self {
        let mut pairs = vec![(old.to_string(), new.to_string())];
        let plain_pair = (plain(old).to_string(), plain(new).to_string());
        if plain_pair != pairs[0] {
            pairs.push(plain_pair);
        }
        pairs.sort_by_key(|(from, _)| std::cmp::Reverse(from.len()));
        Self { pairs }
    }

    /// The value moved to the new root, computed once; `None` when it is not under the old one.
    fn value(&self, text: &str) -> Option<String> {
        self.pairs
            .iter()
            .find_map(|(from, to)| under(text, from).map(|rest| format!("{to}{rest}")))
    }

    fn json(&self, value: &mut serde_json::Value) -> bool {
        match value {
            serde_json::Value::String(text) => match self.value(text) {
                Some(moved) => {
                    *text = moved;
                    true
                }
                None => false,
            },
            serde_json::Value::Array(items) => items
                .iter_mut()
                .fold(false, |changed, item| self.json(item) | changed),
            serde_json::Value::Object(fields) => {
                let mut changed = false;
                let mut moved = serde_json::Map::new();
                for (name, mut item) in std::mem::take(fields) {
                    changed |= self.json(&mut item);
                    let name = match self.value(&name) {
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

    /// The JSON text with its string values moved, or `None` when nothing moved or it is not JSON.
    fn json_text(&self, text: &str) -> Option<String> {
        let mut value: serde_json::Value = serde_json::from_str(text).ok()?;
        self.json(&mut value).then(|| value.to_string())
    }
}

fn rename_markers(connection: &Connection, mapping: &Mapping) -> anyhow::Result<usize> {
    let mut renamed = 0;
    for prefix in KEYED_PREFIXES {
        let mut statement = connection.prepare(SELECT_MARKERS)?;
        let rows = statement
            .query_map([format!("{}%", prefix.replace('%', "\\%"))], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        for (key, value) in rows {
            let Some(tree) = key
                .strip_prefix(prefix)
                .and_then(|path| mapping.value(path))
            else {
                continue;
            };
            let value = mapping
                .json_text(&value)
                .or_else(|| mapping.value(&value))
                .unwrap_or(value);
            connection.execute(
                "INSERT OR IGNORE INTO meta (key, value) VALUES (?1, ?2)",
                [format!("{prefix}{tree}"), value],
            )?;
            connection.execute("DELETE FROM meta WHERE key = ?1", [&key])?;
            renamed += 1;
        }
    }
    Ok(renamed)
}

fn rewrite_runs(connection: &Connection, mapping: &Mapping) -> anyhow::Result<usize> {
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
        let new_dir = mapping.value(&run_dir);
        let new_workspace = mapping.value(&workspace);
        let new_vault = vault.as_deref().and_then(|text| mapping.value(text));
        let new_data = mapping.json_text(&data);
        let new_native = native.as_deref().and_then(|text| mapping.json_text(text));
        if [&new_dir, &new_workspace, &new_vault, &new_data, &new_native]
            .iter()
            .all(|moved| moved.is_none())
        {
            continue;
        }
        connection
            .execute(
                UPDATE_RUN_PATHS,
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
        rewritten += 1;
    }
    Ok(rewritten)
}

fn rewrite_note_paths(connection: &Connection, mapping: &Mapping) -> anyhow::Result<usize> {
    let paths = {
        let mut statement = connection.prepare(SELECT_NOTE_PATHS)?;
        let rows = statement
            .query_map([], |row| row.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        rows
    };
    let mut rewritten = 0;
    for path in paths {
        if let Some(moved) = mapping.value(&path) {
            connection.execute(UPDATE_NOTE_PATH, [&path, &moved])?;
            rewritten += 1;
        }
    }
    Ok(rewritten)
}

#[cfg(test)]
#[path = "../tests/unit/state_rebind_tests.rs"]
mod tests;
