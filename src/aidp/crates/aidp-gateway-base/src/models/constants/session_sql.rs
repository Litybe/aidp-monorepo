//! SQL and `meta` keys of the sessions table.

/// `meta` row marking the legacy `sessions/<id>.json` files as imported.
pub const META_SESSIONS_IMPORTED: &str = "sessions_imported";
/// `meta` row listing the legacy session files the import could not read.
pub const META_SESSIONS_REPORT: &str = "sessions_import_report";
/// `meta` row holding how many legacy records an unfinished import already brought in.
pub const META_SESSIONS_PROGRESS: &str = "sessions_import_progress";
/// Importer kind recorded when the session import is given up.
pub const IMPORT_KIND_SESSIONS: &str = "sessions";
/// Extension of a legacy session record.
pub const LEGACY_RECORD_EXTENSION: &str = ".json";
/// Rows a paged read of the sessions holds in memory at once.
pub const SESSION_PAGE_SIZE: usize = 256;
/// Rows a `search` with no limit returns.
pub const DEFAULT_SEARCH_LIMIT: usize = 200;

/// Keeps the sessions of a ticket still to merge (a merged one is `done`), and those of no known ticket active since `?`.
pub const OPEN_TICKET_CLAUSE: &str =
    "(ticket_key IN (SELECT key FROM tickets WHERE status NOT IN ('done', 'cancelled')) \
OR (activity_at >= ? AND NOT EXISTS (SELECT 1 FROM tickets WHERE key = ticket_key)))";
pub const ORDER_BY_START: &str = " ORDER BY started_at DESC";
pub const ORDER_BY_ACTIVITY: &str = " ORDER BY activity_at DESC";

/// Whole-record upsert that never moves a final record back to queued or running, so a stale writer cannot undo an orphan pass.
pub const UPSERT_SESSION: &str = "INSERT INTO sessions (id, project_id, project_name, status, is_final, started_at, ended_at, archived, template_id, target, title, origin_kind, origin_ref, ticket_key, workspace_key, cost_usd, data) \
VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17) \
ON CONFLICT(id) DO UPDATE SET project_id = excluded.project_id, project_name = excluded.project_name, status = excluded.status, is_final = excluded.is_final, started_at = excluded.started_at, ended_at = excluded.ended_at, archived = excluded.archived, template_id = excluded.template_id, target = excluded.target, title = excluded.title, origin_kind = excluded.origin_kind, origin_ref = excluded.origin_ref, ticket_key = excluded.ticket_key, workspace_key = excluded.workspace_key, cost_usd = excluded.cost_usd, data = excluded.data \
WHERE sessions.is_final = 0 OR excluded.is_final = 1";
pub const IMPORT_SESSION: &str = "INSERT OR IGNORE INTO sessions (id, project_id, project_name, status, is_final, started_at, ended_at, archived, template_id, target, title, origin_kind, origin_ref, ticket_key, workspace_key, cost_usd, data) \
VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)";
/// Keys of the immutable launch fields kept in `session_cold`, never in `sessions.data`.
pub const COLD_KEYS: [&str; 2] = ["prompt", "inputs"];
/// Lets the next upsert of an ended session, relaunched by the user, take it out of its final status.
pub const REOPEN_SESSION: &str = "UPDATE sessions SET is_final = 0 WHERE id = ?1";
/// The start request a restart replays to relaunch a session, kept beside its prompt.
pub const SET_SESSION_REQUEST: &str =
    "UPDATE session_cold SET request = ?2 WHERE session = (SELECT num FROM sessions WHERE id = ?1)";
/// Drops the stored start request once its session is final: it can hold tokens and is never replayed again.
pub const CLEAR_SESSION_REQUEST: &str = "UPDATE session_cold SET request = NULL WHERE request IS NOT NULL AND session = (SELECT num FROM sessions WHERE id = ?1)";
pub const SELECT_SESSION_REQUEST: &str =
    "SELECT c.request FROM session_cold c JOIN sessions s ON s.num = c.session WHERE s.id = ?1";
pub const INSERT_SESSION_COLD: &str = "INSERT OR IGNORE INTO session_cold (session, prompt, inputs) SELECT num, ?2, ?3 FROM sessions WHERE id = ?1";
pub const DELETE_SESSION_COLD: &str =
    "DELETE FROM session_cold WHERE session = (SELECT num FROM sessions WHERE id = ?1)";
pub const SELECT_SESSION: &str = "SELECT s.data, c.prompt, c.inputs FROM sessions s LEFT JOIN session_cold c ON c.session = s.num WHERE s.id = ?1";
pub const SESSION_EXISTS: &str = "SELECT 1 FROM sessions WHERE id = ?1";
pub const DELETE_SESSION: &str = "DELETE FROM sessions WHERE id = ?1";
pub const SELECT_OPEN_SESSIONS: &str = "SELECT s.data, c.prompt, c.inputs FROM sessions s LEFT JOIN session_cold c ON c.session = s.num WHERE s.is_final = 0 ORDER BY s.started_at";
pub const COUNT_SESSIONS: &str = "SELECT COUNT(*) FROM sessions";
pub const SELECT_ORPHANED_IDS: &str =
    "SELECT id FROM sessions WHERE status = 'orphaned' ORDER BY id";
pub const WORKSPACE_IN_USE: &str =
    "SELECT 1 FROM sessions WHERE workspace_key = ?1 AND archived = 0 AND id != ?2 LIMIT 1";

/// `kind` of the journal rows written for sessions.
pub const TRANSITION_KIND_SESSION: i64 = 1;
pub const INSERT_TRANSITION: &str = "INSERT INTO transitions (kind, entity, seq, event, to_state, at_ms) \
SELECT ?1, num, COALESCE((SELECT MAX(seq) FROM transitions WHERE kind = ?1 AND entity = sessions.num), 0) + 1, ?3, ?4, ?5 FROM sessions WHERE id = ?2";
pub const SELECT_TRANSITIONS: &str = "SELECT event, to_state FROM transitions WHERE kind = ?1 AND entity = (SELECT num FROM sessions WHERE id = ?2) ORDER BY seq";
pub const DELETE_TRANSITIONS: &str =
    "DELETE FROM transitions WHERE kind = ?1 AND entity = (SELECT num FROM sessions WHERE id = ?2)";
/// Most sessions whose detail one start purges.
pub const SESSION_PURGE_BATCH: usize = 200;
/// Final, unpinned sessions ended before `?1` whose detail is not purged yet, oldest first; `sessions_purgeable` serves it.
pub const SELECT_PURGEABLE_SESSIONS: &str = "SELECT id FROM sessions WHERE is_final = 1 AND detail_purged = 0 AND ended_at < ?1 AND COALESCE(json_extract(data, '$.pinned'), 0) = 0 ORDER BY ended_at LIMIT ?2";
pub const MARK_DETAIL_PURGED: &str = "UPDATE sessions SET detail_purged = 1 WHERE id = ?1";

/// Replay data of a queued session: its dispatch order, wait reason and raw start request.
pub const INSERT_SESSION_QUEUE: &str = "INSERT OR REPLACE INTO session_queue (session, priority, queued_at_ms, workspace_key, reason, request) SELECT num, ?2, ?3, ?4, ?5, ?6 FROM sessions WHERE id = ?1";
pub const DELETE_SESSION_QUEUE: &str =
    "DELETE FROM session_queue WHERE session = (SELECT num FROM sessions WHERE id = ?1)";
pub const UPDATE_QUEUE_PRIORITY: &str = "UPDATE session_queue SET priority = ?2 WHERE session = (SELECT num FROM sessions WHERE id = ?1)";
pub const SELECT_SESSION_QUEUE: &str = "SELECT s.data, q.priority, q.queued_at_ms, q.workspace_key, q.reason, q.request FROM session_queue q JOIN sessions s ON s.num = q.session";
pub const DELETE_ORPHAN_QUEUE_ROWS: &str =
    "DELETE FROM session_queue WHERE session NOT IN (SELECT num FROM sessions)";
pub const SELECT_QUEUE_ROW_IDS: &str =
    "SELECT s.id FROM session_queue q JOIN sessions s ON s.num = q.session";
/// Suffix of the event file of a session, after its id.
pub const EVENTS_FILE_SUFFIX: &str = ".events.jsonl";
