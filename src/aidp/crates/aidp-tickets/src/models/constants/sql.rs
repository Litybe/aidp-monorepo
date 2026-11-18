/// Columns of `tickets` in the order every ticket statement binds them.
pub const TICKET_COLUMNS: &str = "key, key_prefix, key_number, service, status, source, issue_type, priority_rank, archived, summary, body, extra, data, github_repo, github_number, blocked_reason, run_id, session_id, pr_number, created_at_ms, updated_at_ms";
/// Placeholders matching [`TICKET_COLUMNS`].
pub const TICKET_PLACEHOLDERS: &str = "?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21";
/// Upsert of one ticket; an archived ticket reopened by a save is live again.
pub const UPSERT_TICKET: &str = "INSERT INTO tickets (key, key_prefix, key_number, service, status, source, issue_type, priority_rank, archived, summary, body, extra, data, github_repo, github_number, blocked_reason, run_id, session_id, pr_number, created_at_ms, updated_at_ms) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21) ON CONFLICT(key) DO UPDATE SET key_prefix = excluded.key_prefix, key_number = excluded.key_number, service = excluded.service, status = excluded.status, source = excluded.source, issue_type = excluded.issue_type, priority_rank = excluded.priority_rank, archived = CASE WHEN excluded.status IN ('done', 'cancelled') THEN tickets.archived ELSE 0 END, summary = excluded.summary, body = excluded.body, extra = excluded.extra, data = excluded.data, github_repo = excluded.github_repo, github_number = excluded.github_number, blocked_reason = excluded.blocked_reason, run_id = excluded.run_id, session_id = excluded.session_id, pr_number = excluded.pr_number, created_at_ms = excluded.created_at_ms, updated_at_ms = excluded.updated_at_ms, revision = tickets.revision + 1";
/// Insert used by the import: an existing row always wins.
pub const IMPORT_TICKET: &str = "INSERT OR IGNORE INTO tickets (key, key_prefix, key_number, service, status, source, issue_type, priority_rank, archived, summary, body, extra, data, github_repo, github_number, blocked_reason, run_id, session_id, pr_number, created_at_ms, updated_at_ms) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21)";
/// One ticket by key.
pub const SELECT_TICKET: &str = "SELECT data, body, extra FROM tickets WHERE key = ?1";
/// Whether a key exists.
pub const TICKET_EXISTS: &str = "SELECT 1 FROM tickets WHERE key = ?1";
/// Base of every filtered listing; conditions are appended.
pub const SELECT_TICKETS: &str = "SELECT data FROM tickets";
/// Highest number allocated under a key prefix.
pub const MAX_KEY_NUMBER: &str =
    "SELECT COALESCE(MAX(key_number), 0) FROM tickets WHERE key_prefix = ?1";
/// Moves a ticket to another service.
pub const UPDATE_SERVICE: &str =
    "UPDATE tickets SET service = ?2, revision = revision + 1 WHERE key = ?1";
/// Marks a ticket archived.
pub const MARK_ARCHIVED: &str =
    "UPDATE tickets SET archived = 1, revision = revision + 1 WHERE key = ?1 AND archived = 0";
/// Tickets the archive sweep may archive.
pub const SELECT_ARCHIVABLE: &str = "SELECT data FROM tickets WHERE archived = 0 AND status IN ('done', 'cancelled') AND updated_at_ms < ?1";
/// Appends one journal event.
pub const INSERT_EVENT: &str = "INSERT INTO ticket_events (at_ms, ticket_key, from_status, to_status, actor, reason, session_id) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)";
/// Appends one journal event unless an identical one (same instant, key, transition, actor,
/// reason and session) is already there.
pub const INSERT_EVENT_IF_ABSENT: &str = "INSERT INTO ticket_events (at_ms, ticket_key, from_status, to_status, actor, reason, session_id) SELECT ?1, ?2, ?3, ?4, ?5, ?6, ?7 WHERE NOT EXISTS (SELECT 1 FROM ticket_events WHERE at_ms = ?1 AND ticket_key = ?2 AND from_status IS ?3 AND to_status = ?4 AND actor = ?5 AND reason IS ?6 AND session_id IS ?7)";
/// The newest events by instant (ties by insertion), optionally of one ticket (`?1` NULL means all), newest first.
pub const SELECT_EVENTS: &str = "SELECT at_ms, ticket_key, from_status, to_status, actor, reason, session_id FROM ticket_events WHERE (?1 IS NULL OR ticket_key = ?1) ORDER BY at_ms DESC, id DESC LIMIT ?2";
/// Reads one `meta` row.
pub const SELECT_META: &str = "SELECT value FROM meta WHERE key = ?1";
/// Writes one `meta` row.
pub const UPSERT_META: &str = "INSERT INTO meta (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value";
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
