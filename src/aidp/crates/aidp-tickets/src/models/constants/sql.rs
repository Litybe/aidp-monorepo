/// Columns of `tickets` after the key, in the order every ticket write binds them.
pub const TICKET_HOT_COLUMNS: [&str; 18] = [
    "key_prefix",
    "key_number",
    "service",
    "status",
    "source",
    "issue_type",
    "priority_rank",
    "archived",
    "summary",
    "data",
    "github_repo",
    "github_number",
    "blocked_reason",
    "run_id",
    "session_id",
    "pr_number",
    "created_at_ms",
    "updated_at_ms",
];
/// Position of `archived` in [`TICKET_HOT_COLUMNS`].
pub const ARCHIVED_COLUMN: usize = 7;
/// Inserts one new ticket row, key first.
pub const INSERT_TICKET: &str = "INSERT INTO tickets (key, key_prefix, key_number, service, status, source, issue_type, priority_rank, archived, summary, data, github_repo, github_number, blocked_reason, run_id, session_id, pr_number, created_at_ms, updated_at_ms) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19)";
/// Insert used by the import: an existing row always wins.
pub const IMPORT_TICKET: &str = "INSERT OR IGNORE INTO tickets (key, key_prefix, key_number, service, status, source, issue_type, priority_rank, archived, summary, data, github_repo, github_number, blocked_reason, run_id, session_id, pr_number, created_at_ms, updated_at_ms) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19)";
/// The stored `num` and hot columns of one ticket, in [`TICKET_HOT_COLUMNS`] order.
pub const SELECT_TICKET_HOT: &str = "SELECT num, key_prefix, key_number, service, status, source, issue_type, priority_rank, archived, summary, data, github_repo, github_number, blocked_reason, run_id, session_id, pr_number, created_at_ms, updated_at_ms, detail_purged FROM tickets WHERE key = ?1";
/// Stores the body and extra keys of ticket `num`, touching the row only when one differs.
pub const UPSERT_TICKET_COLD: &str = "INSERT INTO ticket_cold (ticket, body, extra) VALUES (?1, ?2, ?3) ON CONFLICT(ticket) DO UPDATE SET body = excluded.body, extra = excluded.extra WHERE ticket_cold.body IS NOT excluded.body OR ticket_cold.extra IS NOT excluded.extra";
/// Bumps the write counter of ticket `num`.
pub const BUMP_TICKET_REVISION: &str = "UPDATE tickets SET revision = revision + 1 WHERE num = ?1";
pub const SELECT_TICKET: &str = "SELECT t.data, COALESCE(c.body, ''), COALESCE(c.extra, '') FROM tickets t LEFT JOIN ticket_cold c ON c.ticket = t.num WHERE t.key = ?1";
/// Whether a key exists.
pub const TICKET_EXISTS: &str = "SELECT 1 FROM tickets WHERE key = ?1";
/// Base of every filtered listing; conditions are appended.
pub const SELECT_TICKETS: &str = "SELECT data FROM tickets";
/// Unarchived rows whose local parent is `?1` or whose GitHub parent is number `?2`.
pub const SELECT_CHILD_CANDIDATES: &str = "SELECT data FROM tickets WHERE archived = 0 AND CASE WHEN json_valid(data) THEN json_extract(data, '$.autopilot.links.parent') = ?1 OR json_extract(data, '$.github.parent') = ?2 END";
/// Highest number allocated under a key prefix.
pub const MAX_KEY_NUMBER: &str =
    "SELECT COALESCE(MAX(key_number), 0) FROM tickets WHERE key_prefix = ?1";
/// Moves a ticket to another service.
pub const UPDATE_SERVICE: &str =
    "UPDATE tickets SET service = ?2, revision = revision + 1 WHERE key = ?1";
/// Marks a ticket archived.
pub const MARK_ARCHIVED: &str =
    "UPDATE tickets SET archived = 1, revision = revision + 1 WHERE key = ?1 AND archived = 0";
/// Tickets the archive sweep may archive: a row whose `data` is not JSON is skipped.
pub const SELECT_ARCHIVABLE: &str = "SELECT key FROM tickets WHERE archived = 0 AND status IN ('done', 'cancelled') AND updated_at_ms < ?1 AND json_valid(data)";
/// Appends one journal event.
pub const INSERT_EVENT: &str = "INSERT INTO ticket_events (at_ms, ticket_key, from_status, to_status, actor, reason, session_id) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)";
/// Appends one journal event unless an identical one (same instant, key, transition, actor,
/// reason and session) is already there.
pub const INSERT_EVENT_IF_ABSENT: &str = "INSERT INTO ticket_events (at_ms, ticket_key, from_status, to_status, actor, reason, session_id) SELECT ?1, ?2, ?3, ?4, ?5, ?6, ?7 WHERE NOT EXISTS (SELECT 1 FROM ticket_events WHERE at_ms = ?1 AND ticket_key = ?2 AND from_status IS ?3 AND to_status = ?4 AND actor = ?5 AND reason IS ?6 AND session_id IS ?7)";
/// The newest events by instant (ties by insertion), newest first.
pub const SELECT_EVENTS: &str = "SELECT at_ms, ticket_key, from_status, to_status, actor, reason, session_id FROM ticket_events ORDER BY at_ms DESC, id DESC LIMIT ?1";
/// The newest events of one ticket (`?1`), by instant (ties by insertion), newest first.
pub const SELECT_EVENTS_OF: &str = "SELECT at_ms, ticket_key, from_status, to_status, actor, reason, session_id FROM ticket_events WHERE ticket_key = ?1 ORDER BY at_ms DESC, id DESC LIMIT ?2";
/// Keys of the live bug tickets.
pub const SELECT_BUG_KEYS: &str =
    "SELECT key FROM tickets WHERE issue_type = 'Bug' AND archived = 0";
/// The latest write time of the live tickets of one source written after an instant.
pub const SELECT_LATEST_UPDATE: &str =
    "SELECT MAX(updated_at_ms) FROM tickets WHERE source = ?1 AND updated_at_ms > ?2 AND archived = 0";
/// The live ticket of a service (case-insensitive) carrying a PR number.
pub const SELECT_BY_PR: &str = "SELECT data FROM tickets WHERE pr_number = ?1 AND service = ?2 COLLATE NOCASE AND archived = 0 ORDER BY created_at_ms, key LIMIT 1";
/// Every ticket key, archived included.
pub const SELECT_ALL_KEYS: &str = "SELECT key FROM tickets";
/// Counts tickets, for the import report.
pub const COUNT_TICKETS: &str = "SELECT COUNT(*) FROM tickets";
/// Records the content hash of a note whose ticket row the import inserted, by note path.
pub const RECORD_IMPORTED_NOTE: &str = "INSERT INTO ticket_imported_notes (path, key, content_hash, archived, imported_at_ms) VALUES (?1, ?2, ?3, ?4, ?5) ON CONFLICT(path) DO UPDATE SET key = excluded.key, content_hash = excluded.content_hash, archived = excluded.archived, imported_at_ms = excluded.imported_at_ms";
/// The key and content hash recorded for a note path.
pub const SELECT_IMPORTED_NOTE: &str =
    "SELECT key, content_hash FROM ticket_imported_notes WHERE path = ?1";
/// The path of the note recorded for a key.
pub const SELECT_IMPORTED_NOTE_PATH: &str =
    "SELECT path FROM ticket_imported_notes WHERE key = ?1 LIMIT 1";
/// The write counter of a ticket row.
pub const SELECT_TICKET_REVISION: &str = "SELECT revision FROM tickets WHERE key = ?1";
/// The archived flag of a ticket row.
pub const SELECT_TICKET_ARCHIVED: &str = "SELECT archived FROM tickets WHERE key = ?1";
/// How many notes have a recorded import hash.
pub const COUNT_IMPORTED_NOTES: &str = "SELECT COUNT(*) FROM ticket_imported_notes";
/// Whether the detail (body, extra keys, journal) of a ticket was purged.
pub const SELECT_TICKET_PURGED: &str = "SELECT detail_purged FROM tickets WHERE key = ?1";
/// Archived final tickets whose archive instant is before `?1` and whose detail is not purged yet, oldest first; `tickets_purgeable` serves it.
pub const SELECT_PURGEABLE_TICKETS: &str = "SELECT num, key FROM tickets INDEXED BY tickets_purgeable WHERE archived = 1 AND detail_purged = 0 AND archived_at_ms > 0 AND archived_at_ms < ?1 AND status IN ('done', 'cancelled') ORDER BY archived_at_ms LIMIT ?2";
/// Marks a ticket purged.
pub const MARK_TICKET_PURGED: &str =
    "UPDATE tickets SET detail_purged = 1, revision = revision + 1 WHERE num = ?1";
/// Drops the body and extra keys of ticket `num`.
pub const DELETE_TICKET_COLD: &str = "DELETE FROM ticket_cold WHERE ticket = ?1";
/// Drops the journal of one ticket key.
pub const DELETE_TICKET_EVENTS: &str = "DELETE FROM ticket_events WHERE ticket_key = ?1";

#[cfg(test)]
#[path = "../../../tests/unit/ticket_sql_tests.rs"]
mod tests;
