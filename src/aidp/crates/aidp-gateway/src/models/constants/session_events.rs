//! Bounds of the event log a running session keeps in memory, and how it is paged out.

/// Most recent events of a running session kept in RAM; older ones are read from the JSONL log.
pub const MAX_LIVE_EVENTS: usize = 1000;
/// Serialized size above which the oldest in-memory events of a session are dropped (4 MiB).
pub const MAX_LIVE_EVENT_BYTES: usize = 4 * 1024 * 1024;
/// Events handed to a reader (SSE stream) per page.
pub const EVENTS_PAGE_SIZE: usize = 200;
/// `subtype` of the system session event written when a provider starts its session.
pub const INIT_EVENT_SUBTYPE: &str = "init";
/// Key of the permission mode a system session event reports.
pub const PERMISSION_MODE_KEY: &str = "permissionMode";
