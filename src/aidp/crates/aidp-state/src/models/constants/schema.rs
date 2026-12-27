/// Pragma holding how many migrations ran.
pub const PRAGMA_USER_VERSION: &str = "user_version";

/// Ordered migrations: `user_version` N means the first N ran. Append a file and one line.
pub const MIGRATIONS: &[&str] = &[
    include_str!("../../../migrations/0001_meta.sql"),
    include_str!("../../../migrations/0002_tickets.sql"),
    include_str!("../../../migrations/0003_runs.sql"),
    include_str!("../../../migrations/0004_flows.sql"),
    include_str!("../../../migrations/0005_sessions.sql"),
    include_str!("../../../migrations/0006_ticket_updates.sql"),
    include_str!("../../../migrations/0007_ticket_text_dirty.sql"),
    include_str!("../../../migrations/0008_revisions_and_legacy.sql"),
    include_str!("../../../migrations/0009_imported_notes_by_path.sql"),
    include_str!("../../../migrations/0010_ticket_events_by_instant.sql"),
    include_str!("../../../migrations/0011_transitions.sql"),
    include_str!("../../../migrations/0012_session_cold.sql"),
    include_str!("../../../migrations/0013_session_queue.sql"),
    include_str!("../../../migrations/0014_run_keys.sql"),
    include_str!("../../../migrations/0015_flow_cold.sql"),
    include_str!("../../../migrations/0016_ticket_cold.sql"),
    include_str!("../../../migrations/0017_ticket_partial_indexes.sql"),
    include_str!("../../../migrations/0018_session_relaunch_request.sql"),
    include_str!("../../../migrations/0019_run_cold.sql"),
    include_str!("../../../migrations/0020_run_purge.sql"),
    include_str!("../../../migrations/0021_legacy_documents_purgeable.sql"),
    include_str!("../../../migrations/0022_ticket_purge.sql"),
    include_str!("../../../migrations/0023_owned_sessions.sql"),
    include_str!("../../../migrations/0024_ui_prefs.sql"),
    include_str!("../../../migrations/0025_sessions_recent_id.sql"),
    include_str!("../../../migrations/0026_sessions_activity.sql"),
];
