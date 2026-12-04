//! The conversations Antigravity stores in its own sqlite file, read-only.

use std::path::{Path, PathBuf};

use aidp_agents::path_key::same_path;
use aidp_agents::{ExternalSession, ExternalSessionSummary};
use rusqlite::types::ValueRef;
use rusqlite::{Connection, OpenFlags, Row};

use crate::models::constants::antigravity_sessions::{DATABASE_PARTS, ENTRYPOINT};

const QUERY: &str = "SELECT conversation_id, title, preview, last_modified_time, workspace_uris FROM conversation_summaries ORDER BY last_modified_time DESC";

/// The summaries database under `home`.
pub fn database_path(home: &Path) -> PathBuf {
    DATABASE_PARTS.iter().fold(home.to_path_buf(), |p, part| p.join(part))
}

/// Every conversation, newest first; a missing or unreadable file gives an empty list.
pub fn list_all(home: &Path) -> Vec<ExternalSessionSummary> {
    read(&database_path(home)).unwrap_or_default()
}

/// The conversations of `project_path`, newest first.
pub fn list(home: &Path, project_path: &str) -> Vec<ExternalSession> {
    list_all(home)
        .into_iter()
        .filter(|session| same_path(&session.cwd, project_path))
        .map(|session| ExternalSession {
            id: session.id,
            first_prompt: session.first_prompt,
            modified: session.modified,
        })
        .collect()
}

fn read(file: &Path) -> rusqlite::Result<Vec<ExternalSessionSummary>> {
    if !file.is_file() {
        return Ok(Vec::new());
    }
    let connection = Connection::open_with_flags(file, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let mut statement = connection.prepare(QUERY)?;
    let rows = statement.query_map([], summary_of)?;
    rows.collect()
}

fn summary_of(row: &Row) -> rusqlite::Result<ExternalSessionSummary> {
    let title = text(row, 1)?;
    let first_prompt = if title.trim().is_empty() {
        text(row, 2)?
    } else {
        title
    };
    Ok(ExternalSessionSummary {
        id: text(row, 0)?,
        cwd: first_workspace(&text(row, 4)?),
        git_branch: None,
        first_prompt,
        started: None,
        modified: text(row, 3)?,
        entrypoint: ENTRYPOINT.to_string(),
        cost_usd: None,
        model: None,
    })
}

/// A column as text whatever its sqlite type; NULL is empty.
fn text(row: &Row, index: usize) -> rusqlite::Result<String> {
    Ok(match row.get_ref(index)? {
        ValueRef::Text(bytes) => String::from_utf8_lossy(bytes).into_owned(),
        ValueRef::Integer(value) => value.to_string(),
        ValueRef::Real(value) => value.to_string(),
        ValueRef::Null | ValueRef::Blob(_) => String::new(),
    })
}

/// The first workspace of `uris`: a plain path, a `file://` URI, or a JSON list or lines of them.
fn first_workspace(uris: &str) -> String {
    let trimmed = uris.trim();
    let first = if trimmed.starts_with('[') {
        serde_json::from_str::<Vec<serde_json::Value>>(trimmed)
            .ok()
            .and_then(|items| {
                items.into_iter().find_map(|item| match item {
                    serde_json::Value::String(text) => Some(text),
                    serde_json::Value::Object(map) => ["uri", "path"]
                        .iter()
                        .find_map(|key| map.get(*key)?.as_str().map(str::to_string)),
                    _ => None,
                })
            })
            .unwrap_or_default()
    } else {
        trimmed
            .split(['\n', ','])
            .map(str::trim)
            .find(|part| !part.is_empty())
            .unwrap_or_default()
            .to_string()
    };
    path_of(&first)
}

/// A `file://` URI as a local path; anything else unchanged.
fn path_of(value: &str) -> String {
    let Some(rest) = value.strip_prefix("file://") else {
        return value.to_string();
    };
    let decoded = percent_decode(rest);
    let bytes = decoded.as_bytes();
    let drive = bytes.len() > 2 && bytes[0] == b'/' && bytes[2] == b':';
    if drive {
        decoded[1..].to_string()
    } else {
        decoded
    }
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        let hex = bytes
            .get(index + 1..index + 3)
            .and_then(|pair| std::str::from_utf8(pair).ok())
            .and_then(|pair| u8::from_str_radix(pair, 16).ok());
        match (bytes[index], hex) {
            (b'%', Some(byte)) => {
                out.push(byte);
                index += 3;
            }
            (byte, _) => {
                out.push(byte);
                index += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
#[path = "../tests/unit/antigravity_sessions_tests.rs"]
mod tests;
