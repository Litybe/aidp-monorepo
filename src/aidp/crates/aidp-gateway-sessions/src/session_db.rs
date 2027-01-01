//! The `sessions` table of the state database: where session records live once written.

use crate::models::enums::session_db_error::SessionDbError;
use crate::models::enums::session_event::SessionEvent;
use crate::sessions::workspace_key_of;
use aidp_gateway_base::models::constants::session_sql::*;
use aidp_gateway_base::models::enums::queue_reason::QueueReason;
use aidp_gateway_base::models::enums::session_status::SessionStatus;
use aidp_gateway_base::models::queued_launch::QueuedLaunch;
use aidp_gateway_base::models::session_query::SessionQuery;
use aidp_gateway_base::models::session_record::SessionRecord;
use aidp_gateway_base::store::read_json;
use aidp_state::meta::{meta_get, meta_set};
use aidp_state::models::constants::sql_functions::SQL_UNICODE_LOWER;
use aidp_state::{db::StateDb, import_state};
use rusqlite::types::Value as SqlValue;
use rusqlite::{params, params_from_iter, OptionalExtension, Transaction};
use std::collections::VecDeque;
use std::path::Path;
use std::sync::Arc;

/// True for a status no live process or queue entry is waiting on.
pub fn is_final(status: SessionStatus) -> bool {
    status.is_final()
}

fn write_row(
    transaction: &Transaction,
    sql: &str,
    record: &SessionRecord,
) -> anyhow::Result<usize> {
    let mut value = serde_json::to_value(record)?;
    if let Some(object) = value.as_object_mut() {
        for key in COLD_KEYS {
            object.remove(key);
        }
    }
    let data = value.to_string();
    let changed = transaction.execute(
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
    )?;
    if !record.prompt.is_empty() || record.inputs.is_some() {
        transaction.execute(
            INSERT_SESSION_COLD,
            params![
                record.id,
                record.prompt,
                serde_json::to_string(&record.inputs)?
            ],
        )?;
    }
    if is_final(record.status) {
        transaction.execute(CLEAR_SESSION_REQUEST, [&record.id])?;
    }
    Ok(changed)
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

/// Upserts `record` and, when its status moved off `previous`, appends the journal row in one write.
pub fn save_transition(
    database: &StateDb,
    record: &SessionRecord,
    previous: SessionStatus,
    event: SessionEvent,
) -> anyhow::Result<()> {
    database.write(|transaction| {
        write_row(transaction, UPSERT_SESSION, record)?;
        journal(transaction, record, previous, event)?;
        if record.status != SessionStatus::Queued {
            transaction.execute(DELETE_SESSION_QUEUE, [&record.id])?;
        }
        Ok(())
    })
}

fn journal(
    transaction: &Transaction,
    record: &SessionRecord,
    previous: SessionStatus,
    event: SessionEvent,
) -> anyhow::Result<()> {
    if record.status != previous {
        transaction.execute(
            INSERT_TRANSITION,
            params![
                TRANSITION_KIND_SESSION,
                record.id,
                event.code(),
                record.status.code(),
                chrono::Utc::now().timestamp_millis()
            ],
        )?;
    }
    Ok(())
}

fn insert_queue_row(
    transaction: &Transaction,
    id: &str,
    queued: &QueuedLaunch,
) -> anyhow::Result<()> {
    let queued_at_ms = aidp_util::time::millis_of(&queued.queued_at)
        .unwrap_or_else(|| chrono::Utc::now().timestamp_millis());
    transaction.execute(
        INSERT_SESSION_QUEUE,
        params![
            id,
            queued.priority,
            queued_at_ms,
            queued.workspace_key,
            queued.reason.map(QueueReason::code),
            serde_json::to_string(&queued.request)?
        ],
    )?;
    Ok(())
}

/// [`save_transition`] of a session that moved to `queued`, with its replay row in the same write.
pub fn save_requeued(
    database: &StateDb,
    record: &SessionRecord,
    previous: SessionStatus,
    event: SessionEvent,
    queued: &QueuedLaunch,
) -> anyhow::Result<()> {
    database.write(|transaction| {
        if is_final(previous) {
            transaction.execute(REOPEN_SESSION, [&record.id])?;
        }
        write_row(transaction, UPSERT_SESSION, record)?;
        journal(transaction, record, previous, event)?;
        insert_queue_row(transaction, &record.id, queued)
    })
}

/// Keeps `request` beside the prompt of session `id` until the session is final; false when it has no cold row.
pub fn save_launch_request(
    database: &StateDb,
    id: &str,
    request: &serde_json::Value,
) -> anyhow::Result<bool> {
    let text = serde_json::to_string(request)?;
    let changed = database
        .write(|transaction| Ok(transaction.execute(SET_SESSION_REQUEST, params![id, text])?))?;
    Ok(changed > 0)
}

/// The start request kept for session `id`, if any.
pub fn launch_request(database: &StateDb, id: &str) -> Option<serde_json::Value> {
    let text = database
        .read(|connection| {
            Ok(connection
                .query_row(SELECT_SESSION_REQUEST, [id], |row| {
                    row.get::<_, Option<String>>(0)
                })
                .optional()?
                .flatten())
        })
        .map_err(|error| tracing::warn!(session_id = id, %error, "launch request not read"))
        .ok()??;
    serde_json::from_str(&text).ok()
}

/// Upserts the queued `record` and its replay row in one write.
pub fn save_queued(
    database: &StateDb,
    record: &SessionRecord,
    queued: &QueuedLaunch,
) -> anyhow::Result<()> {
    database.write(|transaction| {
        write_row(transaction, UPSERT_SESSION, record)?;
        insert_queue_row(transaction, &record.id, queued)
    })
}

/// Sets the dispatch priority stored for queued session `id`.
pub fn set_queue_priority(database: &StateDb, id: &str, priority: i32) -> anyhow::Result<()> {
    database.write(|transaction| {
        transaction.execute(UPDATE_QUEUE_PRIORITY, params![id, priority])?;
        Ok(())
    })
}

/// Every launch waiting in the queue, rebuilt from its session row and replay row.
pub fn queued_launches(database: &StateDb) -> Result<Vec<QueuedLaunch>, SessionDbError> {
    let rows = database
        .read(|connection| {
            let mut statement = connection.prepare_cached(SELECT_SESSION_QUEUE)?;
            let rows = statement
                .query_map([], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, i32>(1)?,
                        row.get::<_, i64>(2)?,
                        row.get::<_, Option<String>>(3)?,
                        row.get::<_, Option<u8>>(4)?,
                        row.get::<_, String>(5)?,
                    ))
                })?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(rows)
        })
        .map_err(SessionDbError::Read)?;
    let launches = rows
        .into_iter()
        .filter_map(
            |(data, priority, queued_at_ms, workspace_key, reason, request)| {
                let record = decode(data, StoredCold::default())?;
                if record.status != SessionStatus::Queued {
                    return None;
                }
                let request = serde_json::from_str(&request)
                    .map_err(|error| {
                        tracing::warn!(session_id = %record.id, %error, "queued request unreadable")
                    })
                    .ok()?;
                let queued_at = aidp_util::time::iso_millis(
                    chrono::DateTime::from_timestamp_millis(queued_at_ms)?,
                );
                Some(QueuedLaunch {
                    id: record.id,
                    project_id: record.project_id,
                    project_name: record.project_name,
                    template_id: record.template_id,
                    target: record.target,
                    engine: record.engine,
                    priority,
                    status: SessionStatus::Queued.as_str().to_string(),
                    queued_at,
                    origin: record.origin,
                    workspace_key,
                    reason: reason.and_then(QueueReason::from_code),
                    request,
                })
            },
        )
        .collect();
    Ok(launches)
}

/// Deletes the replay rows no session row backs; returns how many went.
pub fn delete_orphan_queue_rows(database: &StateDb) -> anyhow::Result<usize> {
    database.write(|transaction| Ok(transaction.execute(DELETE_ORPHAN_QUEUE_ROWS, [])?))
}

/// Deletes the replay row of session `id`, leaving the session row alone.
pub fn delete_queue_row(database: &StateDb, id: &str) -> anyhow::Result<()> {
    database.write(|transaction| {
        transaction.execute(DELETE_SESSION_QUEUE, [id])?;
        Ok(())
    })
}

/// The ids of the sessions that have a replay row, usable or not.
pub fn queue_row_ids(database: &StateDb) -> Result<Vec<String>, SessionDbError> {
    database
        .read(|connection| {
            let mut statement = connection.prepare_cached(SELECT_QUEUE_ROW_IDS)?;
            let ids = statement
                .query_map([], |row| row.get::<_, String>(0))?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(ids)
        })
        .map_err(SessionDbError::Read)
}

/// The journaled `(from, event tag, to)` rows of session `id`, oldest first; the first `from` is unknown.
pub fn transitions_of(
    database: &StateDb,
    id: &str,
) -> Vec<(Option<SessionStatus>, &'static str, SessionStatus)> {
    let rows = database
        .read(|connection| {
            let mut statement = connection.prepare_cached(SELECT_TRANSITIONS)?;
            let rows = statement
                .query_map(params![TRANSITION_KIND_SESSION, id], |row| {
                    Ok((row.get::<_, u8>(0)?, row.get::<_, u8>(1)?))
                })?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(rows)
        })
        .map_err(|error| tracing::warn!(session_id = id, %error, "transitions not read"))
        .unwrap_or_default();
    let mut from = None;
    let mut journal = Vec::new();
    for (event, to) in rows {
        let (Some(tag), Some(to)) = (
            SessionEvent::tag_of_code(event),
            SessionStatus::from_code(to),
        ) else {
            continue;
        };
        journal.push((from, tag, to));
        from = Some(to);
    }
    journal
}

type StoredCold = (Option<String>, Option<String>);

fn decode(text: String, cold: StoredCold) -> Option<SessionRecord> {
    let mut record: SessionRecord = serde_json::from_str(&text)
        .map_err(|error| tracing::warn!(%error, "stored session unreadable"))
        .ok()?;
    apply_cold(&mut record, cold);
    Some(record)
}

fn apply_cold(record: &mut SessionRecord, (prompt, inputs): StoredCold) {
    if let Some(prompt) = prompt {
        record.prompt = prompt;
    }
    if let Some(inputs) = inputs {
        record.inputs = serde_json::from_str(&inputs).unwrap_or_default();
    }
}

pub fn get(database: &StateDb, id: &str) -> Option<SessionRecord> {
    database
        .read(|connection| {
            Ok(connection
                .query_row(SELECT_SESSION, [id], |row| {
                    Ok((row.get::<_, String>(0)?, (row.get(1)?, row.get(2)?)))
                })
                .optional()?)
        })
        .map_err(|error| tracing::warn!(session_id = id, %error, "session not read"))
        .ok()
        .flatten()
        .and_then(|(data, cold)| decode(data, cold))
}

pub fn exists(database: &StateDb, id: &str) -> Result<bool, SessionDbError> {
    database
        .read(|connection| {
            Ok(connection
                .query_row(SESSION_EXISTS, [id], |_| Ok(()))
                .optional()?
                .is_some())
        })
        .map_err(SessionDbError::Read)
}

pub fn delete(database: &StateDb, id: &str) -> anyhow::Result<bool> {
    database.write(|transaction| {
        transaction.execute(DELETE_SESSION_COLD, [id])?;
        transaction.execute(DELETE_SESSION_QUEUE, [id])?;
        transaction.execute(DELETE_TRANSITIONS, params![TRANSITION_KIND_SESSION, id])?;
        Ok(transaction.execute(DELETE_SESSION, [id])? > 0)
    })
}

/// Drops the cold row and the journal of up to `limit` final, unpinned sessions ended before `cutoff`, keeping their `sessions` rows; returns their ids.
pub fn purge_details(
    database: &StateDb,
    cutoff: &str,
    limit: usize,
) -> anyhow::Result<Vec<String>> {
    database.write(|transaction| {
        let ids = transaction
            .prepare_cached(SELECT_PURGEABLE_SESSIONS)?
            .query_map(params![cutoff, limit as i64], |row| row.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        for id in &ids {
            transaction.execute(DELETE_SESSION_COLD, [id])?;
            transaction.execute(DELETE_TRANSITIONS, params![TRANSITION_KIND_SESSION, id])?;
            transaction.execute(MARK_DETAIL_PURGED, [id])?;
        }
        Ok(ids)
    })
}

pub fn count(database: &StateDb) -> usize {
    database
        .read(
            |connection| Ok(connection.query_row(COUNT_SESSIONS, [], |row| row.get::<_, i64>(0))?),
        )
        .map(|total| usize::try_from(total).unwrap_or(0))
        .map_err(|error| tracing::warn!(%error, "sessions not counted"))
        .unwrap_or(0)
}

/// How many stored sessions are in `status`, without reading their records.
pub fn count_status(database: &StateDb, status: SessionStatus) -> usize {
    database
        .read(|connection| {
            Ok(connection.query_row(
                "SELECT COUNT(*) FROM sessions WHERE status = ?1",
                [status.as_str()],
                |row| row.get::<_, i64>(0),
            )?)
        })
        .map_err(|error| tracing::warn!(%error, "sessions not counted"))
        .map(|total| usize::try_from(total).unwrap_or(0))
        .unwrap_or(0)
}

/// Every record that is not final: queued or running.
pub fn open_records(database: &StateDb) -> anyhow::Result<Vec<SessionRecord>> {
    database.read(|connection| {
        let mut statement = connection.prepare_cached(SELECT_OPEN_SESSIONS)?;
        let rows = statement
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, (row.get(1)?, row.get(2)?)))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows
            .into_iter()
            .filter_map(|(data, cold)| decode(data, cold))
            .collect())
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
pub fn workspace_in_use(
    database: &StateDb,
    key: &str,
    except_id: &str,
) -> Result<bool, SessionDbError> {
    database
        .read(|connection| {
            Ok(connection
                .query_row(WORKSPACE_IN_USE, [key, except_id], |_| Ok(()))
                .optional()?
                .is_some())
        })
        .map_err(SessionDbError::Read)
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

    fn bind_any(&mut self, column: &str, values: &[String]) {
        let mut slots = Vec::new();
        for value in values {
            self.values.push(value.clone().into());
            slots.push(format!("?{}", self.values.len()));
        }
        self.clauses
            .push(format!("{column} IN ({})", slots.join(", ")));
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
            let lower = SQL_UNICODE_LOWER;
            filter.clauses.push(format!(
                "(instr({lower}(COALESCE(title, '')), ?{slot}) > 0 OR instr({lower}(COALESCE(template_id, '')), ?{slot}) > 0 OR instr({lower}(COALESCE(target, '')), ?{slot}) > 0 OR instr({lower}(project_name), ?{slot}) > 0)"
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
        filter.bind_any("ticket_key", tickets);
    }
    if let Some(origins) = &query.origins {
        filter.bind_any("origin_kind", origins);
    }
    if query.with_ticket {
        filter.clauses.push("ticket_key IS NOT NULL".to_string());
    }
    if let Some(since) = &query.open_ticket_since {
        filter.bind(OPEN_TICKET_CLAUSE, since.clone().into());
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

/// The records matching `query`, newest first (see `by_activity`), with every filter pushed into SQL.
pub fn query(database: &StateDb, query: &SessionQuery) -> Vec<SessionRecord> {
    let Filter { clauses, values } = build_filter(query);
    let mut tail = String::from(if query.by_activity {
        ORDER_BY_ACTIVITY
    } else {
        ORDER_BY_START
    });
    if let Some(limit) = query.limit {
        tail.push_str(&format!(" LIMIT {limit}"));
    }
    read_rows(database, &select_sql(&clauses, &tail), &values)
        .map_err(|error| tracing::warn!(%error, "sessions not read"))
        .unwrap_or_default()
        .into_iter()
        .filter_map(|(_, _, data)| decode(data, StoredCold::default()))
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
            clauses.push(format!("(started_at, id) < (?{started_slot}, ?{id_slot})"));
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
        self.buffer.extend(
            rows.into_iter()
                .filter_map(|(_, _, data)| decode(data, StoredCold::default())),
        );
    }
}

impl Iterator for SessionPages {
    type Item = SessionRecord;

    fn next(&mut self) -> Option<SessionRecord> {
        while self.buffer.is_empty() && !self.exhausted && self.remaining > 0 {
            self.fill();
        }
        let record = self.buffer.pop_front()?;
        self.remaining -= 1;
        Some(record)
    }
}

/// Records read and written per transaction by the import.
const SESSION_IMPORT_BATCH: usize = 50;

/// Imports the legacy `sessions/<id>.json` records once; `None` when it already did (or was given
/// up). A record that cannot be read or written is listed as unreadable and skipped.
pub fn import_directory(database: &StateDb, dir: &Path) -> anyhow::Result<Option<usize>> {
    import_directory_in_batches(database, dir, SESSION_IMPORT_BATCH, None)
}

/// [`import_directory`] with its batch size, stopping early after `stop_after` batches (a test of
/// an interrupted import). The count adds up every pass of a resumed import. An import failing
/// the same way several times in a row is given up until `aidp state import --retry`.
pub fn import_directory_in_batches(
    database: &StateDb,
    dir: &Path,
    batch_size: usize,
    stop_after: Option<usize>,
) -> anyhow::Result<Option<usize>> {
    let imported =
        database.read(|connection| Ok(meta_get(connection, META_SESSIONS_IMPORTED)?.is_some()))?;
    if imported || !dir.is_dir() {
        return Ok(None);
    }
    if import_state::failure(database, IMPORT_KIND_SESSIONS)?.is_some() {
        tracing::debug!(
            "the legacy session import was given up; `aidp state import --retry` retries it"
        );
        return Ok(None);
    }
    match import_pass(database, dir, batch_size, stop_after) {
        Ok(total) => {
            import_state::note_success(database, IMPORT_KIND_SESSIONS)?;
            Ok(total)
        }
        Err(error) => {
            let text = format!("{error:#}");
            if import_state::note_failure(
                database,
                IMPORT_KIND_SESSIONS,
                &text,
                &[dir.display().to_string()],
            )? {
                tracing::warn!("legacy session import given up: {text}");
            }
            Err(error)
        }
    }
}

fn import_pass(
    database: &StateDb,
    dir: &Path,
    batch_size: usize,
    stop_after: Option<usize>,
) -> anyhow::Result<Option<usize>> {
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
    let mut total: usize = database.read(|connection| {
        Ok(meta_get(connection, META_SESSIONS_PROGRESS)?
            .and_then(|text| text.parse().ok())
            .unwrap_or(0))
    })?;
    for (index, batch) in paths.chunks(batch_size.max(1)).enumerate() {
        if stop_after.is_some_and(|limit| index >= limit) {
            return Ok(None);
        }
        let mut records = Vec::new();
        for path in batch {
            match read_json::<Option<SessionRecord>>(path, None) {
                Some(mut record) => {
                    record.use_plain_paths();
                    records.push((path, record));
                }
                None => {
                    tracing::warn!("session record {} unreadable at import", path.display());
                    unreadable.push(path.display().to_string());
                }
            }
        }
        total += database.write(|transaction| {
            let mut inserted = 0;
            for (path, record) in &records {
                match import_state::guarded(transaction, || {
                    write_row(transaction, IMPORT_SESSION, record)
                })? {
                    Ok(count) => inserted += count,
                    Err(error) => {
                        tracing::warn!("session record {} not imported: {error}", path.display());
                        unreadable.push(path.display().to_string());
                    }
                }
            }
            meta_set(
                transaction,
                META_SESSIONS_PROGRESS,
                &(total + inserted).to_string(),
            )?;
            Ok(inserted)
        })?;
    }
    database.write(|transaction| {
        meta_set(
            transaction,
            META_SESSIONS_IMPORTED,
            &aidp_util::time::iso_millis(chrono::Utc::now()),
        )?;
        meta_set(
            transaction,
            META_SESSIONS_REPORT,
            &serde_json::to_string(&unreadable)?,
        )?;
        transaction.execute("DELETE FROM meta WHERE key = ?1", [META_SESSIONS_PROGRESS])?;
        Ok(())
    })?;
    Ok(Some(total))
}

/// The legacy session files the import could not read; `None` when it never ran.
pub fn import_unreadable(database: &StateDb) -> anyhow::Result<Option<Vec<String>>> {
    let text = database.read(|connection| Ok(meta_get(connection, META_SESSIONS_REPORT)?))?;
    Ok(text.map(|text| serde_json::from_str(&text).unwrap_or_default()))
}
