//! The `sessions` table of the state database: where session records live once written.

use crate::models::constants::session_sql::*;
use crate::models::enums::SessionStatus;
use crate::models::SessionQuery;
use crate::sessions::{workspace_key_of, SessionRecord};
use crate::store::read_json;
use aidp_state::StateDb;
use rusqlite::types::Value as SqlValue;
use rusqlite::{params, params_from_iter, OptionalExtension, Transaction};
use std::collections::VecDeque;
use std::path::Path;
use std::sync::Arc;

/// True for a status no live process or queue entry is waiting on.
pub fn is_final(status: SessionStatus) -> bool {
    !matches!(status, SessionStatus::Queued | SessionStatus::Running)
}

fn write_row(
    transaction: &Transaction,
    sql: &str,
    record: &SessionRecord,
) -> anyhow::Result<usize> {
    let data = serde_json::to_string(record)?;
    Ok(transaction.execute(
        sql,
        params![
            record.id,
            record.project_id,
            record.project_name,
            record.status.as_str(),
            i64::from(is_final(record.status)),
            record.started_at,
            record.ended_at,
            i64::from(record.archived),
            record.template_id,
            record.target,
            record.title,
            record.origin.kind,
            record.origin.r#ref,
            crate::ticket_cost::ticket_of(record),
            workspace_key_of(record),
            record.cost_usd,
            data
        ],
    )?)
}

/// Upserts `record`; false, after a warning naming the session, when the stored record is final
/// and `record` is not, so the write was dropped.
pub fn save(database: &StateDb, record: &SessionRecord) -> anyhow::Result<bool> {
    let changed = database.write(|transaction| write_row(transaction, UPSERT_SESSION, record))? > 0;
    if !changed {
        tracing::warn!(
            session_id = %record.id,
            "a stale write to a final session was dropped"
        );
    }
    Ok(changed)
}

fn decode(text: String) -> Option<SessionRecord> {
    serde_json::from_str(&text)
        .map_err(|error| tracing::warn!(%error, "stored session unreadable"))
        .ok()
}

pub fn get(database: &StateDb, id: &str) -> Option<SessionRecord> {
    database
        .read(|connection| {
            Ok(connection
                .query_row(SELECT_SESSION, [id], |row| row.get::<_, String>(0))
                .optional()?)
        })
        .ok()
        .flatten()
        .and_then(decode)
}

pub fn exists(database: &StateDb, id: &str) -> bool {
    database
        .read(|connection| {
            Ok(connection
                .query_row(SESSION_EXISTS, [id], |_| Ok(()))
                .optional()?
                .is_some())
        })
        .unwrap_or(false)
}

pub fn delete(database: &StateDb, id: &str) -> anyhow::Result<bool> {
    database.write(|transaction| Ok(transaction.execute(DELETE_SESSION, [id])? > 0))
}

pub fn count(database: &StateDb) -> usize {
    database
        .read(
            |connection| Ok(connection.query_row(COUNT_SESSIONS, [], |row| row.get::<_, i64>(0))?),
        )
        .map(|total| usize::try_from(total).unwrap_or(0))
        .unwrap_or(0)
}

/// Every record that is not final: queued or running.
pub fn open_records(database: &StateDb) -> anyhow::Result<Vec<SessionRecord>> {
    database.read(|connection| {
        let mut statement = connection.prepare_cached(SELECT_OPEN_SESSIONS)?;
        let rows = statement
            .query_map([], |row| row.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows.into_iter().filter_map(decode).collect())
    })
}

pub fn orphaned_ids(database: &StateDb) -> anyhow::Result<Vec<String>> {
    database.read(|connection| {
        let mut statement = connection.prepare_cached(SELECT_ORPHANED_IDS)?;
        let ids = statement
            .query_map([], |row| row.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(ids)
    })
}

/// True when another unarchived session uses the workspace `key`.
pub fn workspace_in_use(database: &StateDb, key: &str, except_id: &str) -> bool {
    database
        .read(|connection| {
            Ok(connection
                .query_row(WORKSPACE_IN_USE, [key, except_id], |_| Ok(()))
                .optional()?
                .is_some())
        })
        .unwrap_or(false)
}

#[derive(Default)]
struct Filter {
    clauses: Vec<String>,
    values: Vec<SqlValue>,
}

impl Filter {
    fn bind(&mut self, clause: &str, value: SqlValue) {
        self.values.push(value);
        let slot = format!("?{}", self.values.len());
        self.clauses.push(clause.replace('?', &slot));
    }
}

fn build_filter(query: &SessionQuery) -> Filter {
    let mut filter = Filter::default();
    if let Some(status) = query.status {
        filter.bind("status = ?", status.as_str().to_string().into());
    }
    if let Some(project) = &query.project_id {
        filter.bind("project_id = ?", project.clone().into());
    }
    if let Some(text) = query.text.as_deref().map(|text| text.trim().to_lowercase()) {
        if !text.is_empty() {
            filter.values.push(text.into());
            let slot = filter.values.len();
            filter.clauses.push(format!(
                "(instr(lower(COALESCE(title, '')), ?{slot}) > 0 OR instr(lower(COALESCE(template_id, '')), ?{slot}) > 0 OR instr(lower(COALESCE(target, '')), ?{slot}) > 0 OR instr(lower(project_name), ?{slot}) > 0)"
            ));
        }
    }
    if let Some(from) = &query.from {
        filter.bind("started_at >= ?", from.clone().into());
    }
    if let Some(to) = &query.to {
        filter.bind("started_at < ?", to.clone().into());
    }
    if let Some(ticket) = &query.ticket {
        filter.bind("ticket_key = ?", ticket.clone().into());
    }
    if let Some(tickets) = &query.tickets {
        let mut slots = Vec::new();
        for ticket in tickets {
            filter.values.push(ticket.clone().into());
            slots.push(format!("?{}", filter.values.len()));
        }
        filter
            .clauses
            .push(format!("ticket_key IN ({})", slots.join(", ")));
    }
    if query.with_ticket {
        filter.clauses.push("ticket_key IS NOT NULL".to_string());
    }
    filter
}

fn select_sql(clauses: &[String], tail: &str) -> String {
    let mut sql = String::from("SELECT id, started_at, data FROM sessions");
    if !clauses.is_empty() {
        sql.push_str(" WHERE ");
        sql.push_str(&clauses.join(" AND "));
    }
    sql.push_str(tail);
    sql
}

type StoredRow = (String, String, String);

fn read_rows(database: &StateDb, sql: &str, values: &[SqlValue]) -> anyhow::Result<Vec<StoredRow>> {
    database.read(|connection| {
        let mut statement = connection.prepare_cached(sql)?;
        let rows = statement
            .query_map(params_from_iter(values.iter()), |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    })
}

/// The records matching `query`, newest first, with every filter pushed into SQL.
pub fn query(database: &StateDb, query: &SessionQuery) -> Vec<SessionRecord> {
    let Filter { clauses, values } = build_filter(query);
    let mut tail = String::from(" ORDER BY started_at DESC");
    if let Some(limit) = query.limit {
        tail.push_str(&format!(" LIMIT {limit}"));
    }
    read_rows(database, &select_sql(&clauses, &tail), &values)
        .map_err(|error| tracing::warn!(%error, "sessions not read"))
        .unwrap_or_default()
        .into_iter()
        .filter_map(|(_, _, data)| decode(data))
        .collect()
}

/// The records matching `query`, newest first, read a page at a time: memory stays at one page
/// however many sessions match, and the database is free between two pages.
pub fn pages(database: Arc<StateDb>, query: &SessionQuery) -> impl Iterator<Item = SessionRecord> {
    let Filter { clauses, values } = build_filter(query);
    SessionPages {
        database,
        clauses,
        values,
        cursor: None,
        buffer: VecDeque::new(),
        remaining: query.limit.unwrap_or(usize::MAX),
        exhausted: false,
    }
}

struct SessionPages {
    database: Arc<StateDb>,
    clauses: Vec<String>,
    values: Vec<SqlValue>,
    cursor: Option<(String, String)>,
    buffer: VecDeque<SessionRecord>,
    remaining: usize,
    exhausted: bool,
}

impl SessionPages {
    fn fill(&mut self) {
        let mut clauses = self.clauses.clone();
        let mut values = self.values.clone();
        if let Some((started_at, id)) = &self.cursor {
            values.push(started_at.clone().into());
            let started_slot = values.len();
            values.push(id.clone().into());
            let id_slot = values.len();
            clauses.push(format!(
                "(started_at < ?{started_slot} OR (started_at = ?{started_slot} AND id < ?{id_slot}))"
            ));
        }
        let tail = format!(
            " ORDER BY started_at DESC, id DESC LIMIT {}",
            SESSION_PAGE_SIZE.min(self.remaining)
        );
        let rows = read_rows(&self.database, &select_sql(&clauses, &tail), &values)
            .map_err(|error| tracing::warn!(%error, "sessions not read"))
            .unwrap_or_default();
        if rows.len() < SESSION_PAGE_SIZE {
            self.exhausted = true;
        }
        if let Some((id, started_at, _)) = rows.last() {
            self.cursor = Some((started_at.clone(), id.clone()));
        }
        self.buffer
            .extend(rows.into_iter().filter_map(|(_, _, data)| decode(data)));
    }
}

impl Iterator for SessionPages {
    type Item = SessionRecord;

    fn next(&mut self) -> Option<SessionRecord> {
        if self.buffer.is_empty() && !self.exhausted && self.remaining > 0 {
            self.fill();
        }
        let record = self.buffer.pop_front()?;
        self.remaining -= 1;
        Some(record)
    }
}

/// Records read and written per transaction by the import.
const SESSION_IMPORT_BATCH: usize = 50;

/// Imports the legacy `sessions/<id>.json` records once; `None` when it already did.
pub fn import_directory(database: &StateDb, dir: &Path) -> anyhow::Result<Option<usize>> {
    let imported = database.read(|connection| {
        Ok(connection
            .query_row(
                "SELECT value FROM meta WHERE key = ?1",
                [META_SESSIONS_IMPORTED],
                |row| row.get::<_, String>(0),
            )
            .optional()?
            .is_some())
    })?;
    if imported || !dir.is_dir() {
        return Ok(None);
    }
    let mut paths: Vec<std::path::PathBuf> = std::fs::read_dir(dir)
        .map(|entries| {
            entries
                .flatten()
                .map(|entry| entry.path())
                .filter(|path| {
                    path.file_name()
                        .and_then(|name| name.to_str())
                        .is_some_and(|name| name.ends_with(LEGACY_RECORD_EXTENSION))
                })
                .collect()
        })
        .unwrap_or_default();
    paths.sort();
    let mut unreadable: Vec<String> = Vec::new();
    let mut total = 0;
    for batch in paths.chunks(SESSION_IMPORT_BATCH) {
        let mut records = Vec::new();
        for path in batch {
            match read_json::<Option<SessionRecord>>(path, None) {
                Some(record) => records.push(record),
                None => {
                    tracing::warn!("session record {} unreadable at import", path.display());
                    unreadable.push(path.display().to_string());
                }
            }
        }
        total += database.write(|transaction| {
            let mut inserted = 0;
            for record in &records {
                inserted += write_row(transaction, IMPORT_SESSION, record)?;
            }
            Ok(inserted)
        })?;
    }
    database.write(|transaction| {
        transaction.execute(
            "INSERT OR REPLACE INTO meta (key, value) VALUES (?1, ?2)",
            [META_SESSIONS_IMPORTED, &chrono::Utc::now().to_rfc3339()],
        )?;
        transaction.execute(
            "INSERT OR REPLACE INTO meta (key, value) VALUES (?1, ?2)",
            [META_SESSIONS_REPORT, &serde_json::to_string(&unreadable)?],
        )?;
        Ok(())
    })?;
    Ok(Some(total))
}

/// The legacy session files the import could not read; `None` when it never ran.
pub fn import_unreadable(database: &StateDb) -> anyhow::Result<Option<Vec<String>>> {
    let text = database.read(|connection| {
        Ok(connection
            .query_row(
                "SELECT value FROM meta WHERE key = ?1",
                [META_SESSIONS_REPORT],
                |row| row.get::<_, String>(0),
            )
            .optional()?)
    })?;
    Ok(text.map(|text| serde_json::from_str(&text).unwrap_or_default()))
}
