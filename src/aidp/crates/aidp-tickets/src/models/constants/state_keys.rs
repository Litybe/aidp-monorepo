/// `meta` row recording the vault the database serves.
pub const META_VAULT_ROOT: &str = aidp_state::models::constants::plain_path::META_VAULT_ROOT;
/// `meta` row set once the `TODO/` tree was imported.
pub const META_TICKETS_IMPORTED: &str = "tickets_imported";
/// `meta` row holding the JSON report of the import.
pub const META_IMPORT_REPORT: &str = "tickets_import_report";
/// `meta` row set once the legacy journal was re-read for events lost to concatenated lines.
pub const META_JOURNAL_REPAIRED: &str = "tickets_journal_repaired";
/// `meta` row set once the note hashes lost by the first version 9 migration were recovered.
pub const META_NOTE_HASHES_RECOVERED: &str = "tickets_note_hashes_recovered";
/// `meta` row holding the last allocated ticket number.
pub const META_COUNTER: &str = "tickets.counter";
/// `meta` row holding the budget guard's learned statistics.
pub const META_BUDGET_STATS: &str = "tickets.budget_stats";
/// `meta` row holding the raised per-ticket ceilings.
pub const META_TICKET_CEILINGS: &str = "tickets.ticket_ceilings";
/// `meta` row holding the report of the last GitHub sync.
pub const META_GITHUB_SYNC: &str = "tickets.github_sync";

/// Hand-edited settings file, in the state directory.
pub const CONFIG_FILE: &str = "config.yaml";
/// Hand-edited routing file, in the state directory.
pub const ROUTING_FILE: &str = "routing.yaml";
/// Largest `config.yaml` whose content is hashed to catch an edit that keeps the stamp.
pub const CONFIG_HASH_MAX_BYTES: u64 = 64 * 1024;
/// Separator of a setting path such as `gateway.max_live_sessions`.
pub const SETTING_PATH_SEPARATOR: &str = ".";

/// Legacy ticket folder of the vault, read only by the import.
pub const LEGACY_TODO_DIR: &str = "TODO";
/// Legacy machine-state folder under the ticket folder.
pub const LEGACY_STATE_DIR: &str = ".state";
/// Legacy per-service folder of finished tickets.
pub const LEGACY_ARCHIVE_DIR: &str = "archive";
/// Legacy transition journal.
pub const LEGACY_EVENTS_FILE: &str = "ticket-events.jsonl";
/// Legacy key counter.
pub const LEGACY_COUNTER_FILE: &str = "counter.json";
/// Legacy budget statistics.
pub const LEGACY_BUDGET_STATS_FILE: &str = "budget-stats.json";
/// Legacy raised ceilings.
pub const LEGACY_TICKET_BUDGET_FILE: &str = "ticket-budget.json";
/// Legacy GitHub sync report.
pub const LEGACY_GITHUB_SYNC_FILE: &str = "github-sync.json";
/// Extension of a legacy ticket note.
pub const LEGACY_NOTE_EXTENSION: &str = ".md";
/// Legacy dispatcher state, kept under the legacy machine-state folder.
pub const LEGACY_DISPATCHER_FILE: &str = "dispatcher.json";

/// Write counter of a ticket row nothing wrote since the import (the column default).
pub const IMPORTED_REVISION: i64 = 1;

/// Importer kind recorded when the ticket import is given up.
pub const IMPORT_KIND_TICKETS: &str = "tickets";
