//! Names of the feed that carries ticket texts from the state database into the memory index.

/// Event the dispatcher publishes after every tick.
pub const EVENT_DISPATCHER_TICK: &str = "dispatcher.tick";
/// `meta` row marking the one-time queueing of every existing ticket text.
pub const META_TICKET_TEXT_SEEDED: &str = "ticket_text_seeded";
/// Trigger of the job that indexes the pending ticket texts.
pub const TRIGGER_TICKET_TEXT: &str = "ticket-text";
/// Pending ticket texts read and indexed per round.
pub const TICKET_TEXT_BATCH: usize = 100;
/// Rounds one job may run before it leaves the rest to the next one.
pub const TICKET_TEXT_MAX_ROUNDS: usize = 1000;
/// Whether a ticket text waits to be indexed.
pub const PENDING_EXISTS: &str = "SELECT 1 FROM ticket_text_dirty LIMIT 1";
/// The oldest pending ticket texts with their current text; a deleted ticket has no text.
pub const PENDING_BATCH: &str = "SELECT d.key, d.queued_at_ms, t.service, t.summary, c.body FROM ticket_text_dirty d LEFT JOIN tickets t ON t.key = d.key LEFT JOIN ticket_cold c ON c.ticket = t.num ORDER BY d.queued_at_ms, d.key LIMIT ?1";
/// Removes a pending entry unless the ticket text changed again since it was read.
pub const CLEAR_PENDING: &str =
    "DELETE FROM ticket_text_dirty WHERE key = ?1 AND queued_at_ms = ?2";
/// Queues every existing ticket once.
pub const SEED_PENDING: &str =
    "INSERT OR IGNORE INTO ticket_text_dirty (key, queued_at_ms) SELECT key, 0 FROM tickets";
/// Reads one `meta` row.
pub const SELECT_META: &str = "SELECT value FROM meta WHERE key = ?1";
/// Writes one `meta` row.
pub const UPSERT_META: &str = "INSERT OR REPLACE INTO meta (key, value) VALUES (?1, ?2)";
