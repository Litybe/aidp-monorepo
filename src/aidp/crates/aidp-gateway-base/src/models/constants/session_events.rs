//! Bounds of the event log a running session keeps in memory, and how it is paged out.

use aidp_agents::models::enums::session_event_kind::SessionEventKind;

/// Events in which the user or the agent says something: they date the last activity of a session.
pub const ACTIVITY_KINDS: [SessionEventKind; 5] = [
    SessionEventKind::UserMessage,
    SessionEventKind::UserReply,
    SessionEventKind::Text,
    SessionEventKind::Question,
    SessionEventKind::TurnEnd,
];
/// Most recent events of a running session kept in RAM; older ones are read from the JSONL log.
pub const MAX_LIVE_EVENTS: usize = 1000;
/// Serialized size above which the oldest in-memory events of a session are dropped (4 MiB).
pub const MAX_LIVE_EVENT_BYTES: usize = 4 * 1024 * 1024;
/// Events handed to a reader (SSE stream) per page.
pub const EVENTS_PAGE_SIZE: usize = 200;
/// Events a session buffers before its log file is written.
pub const EVENT_FLUSH_COUNT: usize = 64;
/// Longest a buffered event waits for the next append before the log file is written.
pub const EVENT_FLUSH_INTERVAL: std::time::Duration = std::time::Duration::from_secs(2);
