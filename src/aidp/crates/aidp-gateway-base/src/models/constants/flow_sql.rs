//! SQL and `meta` keys of the flow tables.

pub use aidp_util::names::PIPELINES_DIR;

/// `meta` row prefix marking a vault's flow tree as imported; the key ends with the vault path.
pub const META_FLOWS_IMPORTED_PREFIX: &str =
    aidp_state::models::constants::plain_path::META_FLOWS_IMPORTED_PREFIX;
/// `meta` row prefix of the report an import stored; the key ends with the vault path.
pub const META_FLOWS_REPORT_PREFIX: &str =
    aidp_state::models::constants::plain_path::META_FLOWS_REPORT_PREFIX;
/// `meta` row prefix of the totals an unfinished flow import already brought in.
pub const META_FLOWS_PROGRESS_PREFIX: &str =
    aidp_state::models::constants::plain_path::META_FLOWS_PROGRESS_PREFIX;
/// Importer kind prefix recorded when the flow import is given up.
pub const IMPORT_KIND_FLOWS: &str = aidp_state::models::constants::plain_path::IMPORT_KIND_FLOWS;
/// Folder of a flow inside its ticket folder.
pub const FLOW_DIR: &str = "flow";
/// Legacy flow state file, read only by the import.
pub const LEGACY_STATE_FILE: &str = "state.json";
/// Legacy flow runtime file, read only by the import.
pub const LEGACY_RUNTIME_FILE: &str = "runtime.json";
/// Legacy flow journal file, read only by the import.
pub const LEGACY_JOURNAL_FILE: &str = "journal.jsonl";
/// Legacy run index folder of the state directory, read only by the import.
pub const LEGACY_INDEX_DIR: &str = "flows";
/// Legacy run index file, read only by the import.
pub const LEGACY_INDEX_FILE: &str = "index.json";
/// Folder of the numbered test reports.
pub const REPORTS_DIR: &str = "reports";
/// Folder of the inputs of a flow.
pub const INPUTS_DIR: &str = "inputs";
/// Extension of a report.
pub const REPORT_EXTENSION: &str = "md";

pub const UPSERT_FLOW: &str = "INSERT INTO flows (key, repo, service, flow, status, current_step, is_active, updated_at, state) \
VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9) \
ON CONFLICT(key) DO UPDATE SET repo = excluded.repo, service = excluded.service, flow = excluded.flow, status = excluded.status, current_step = excluded.current_step, is_active = excluded.is_active, updated_at = excluded.updated_at, state = excluded.state, detail_purged = CASE WHEN excluded.is_active = 1 THEN 0 ELSE flows.detail_purged END \
WHERE flows.state IS NOT excluded.state OR flows.repo IS NOT excluded.repo OR flows.flow IS NOT excluded.flow OR flows.service IS NOT excluded.service";
/// Writes the frozen definition and ticket snapshot of a flow once; a later save rewrites them only when they differ.
pub const UPSERT_FLOW_COLD: &str =
    "INSERT INTO flow_cold (flow, def, ticket) SELECT num, ?2, ?3 FROM flows WHERE key = ?1 \
ON CONFLICT(flow) DO UPDATE SET def = excluded.def, ticket = excluded.ticket \
WHERE flow_cold.def IS NOT excluded.def OR flow_cold.ticket IS NOT excluded.ticket";
pub const INSERT_IMPORTED_FLOW: &str = "INSERT OR IGNORE INTO flows (key, repo, service, flow, status, current_step, is_active, updated_at, report_count, state, runtime) \
VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)";
pub const SELECT_STATE: &str = "SELECT f.state, c.def, c.ticket, f.flow FROM flows f LEFT JOIN flow_cold c ON c.flow = f.num WHERE f.key = ?1 AND f.state IS NOT NULL";
pub const SELECT_RUNTIME: &str = "SELECT runtime FROM flows WHERE key = ?1 AND state IS NOT NULL";
pub const UPSERT_RUNTIME: &str = "INSERT INTO flows (key, repo, runtime) VALUES (?1, ?2, ?3) ON CONFLICT(key) DO UPDATE SET runtime = excluded.runtime WHERE flows.runtime IS NOT excluded.runtime";
pub const BUMP_REPORT_COUNT: &str =
    "UPDATE flows SET report_count = report_count + 1 WHERE key = ?1 RETURNING report_count";
pub const INSERT_JOURNAL: &str =
    "INSERT INTO flow_journal (key, at, line, actor, entry_id) VALUES (?1, ?2, ?3, ?4, ?5)";
pub const SELECT_JOURNAL: &str =
    "SELECT at, line, actor, entry_id FROM flow_journal WHERE key = ?1 ORDER BY seq";
pub const SELECT_ALL_FLOWS: &str = "SELECT key, repo, service, flow, status, current_step, updated_at FROM flows WHERE state IS NOT NULL ORDER BY key";
pub const SELECT_ACTIVE_FLOWS: &str = "SELECT key, repo, service, flow, status, current_step, updated_at FROM flows WHERE is_active = 1";
/// The active flows whose key or ticket snapshot (cold row, or state of an imported flow) is `?1`.
pub const SELECT_ACTIVE_FLOWS_NAMING: &str = "SELECT f.key, f.repo, f.service, f.flow, f.status, f.current_step, f.updated_at FROM flows f LEFT JOIN flow_cold c ON c.flow = f.num WHERE f.is_active = 1 AND (f.key = ?1 OR CASE WHEN json_valid(c.ticket) THEN json_extract(c.ticket, '$.key') = ?1 END OR CASE WHEN json_valid(f.state) THEN json_extract(f.state, '$.ticket.key') = ?1 END) ORDER BY f.updated_at DESC, f.key";
pub const SELECT_ONE_FLOW: &str =
    "SELECT key, repo, service, flow, status, current_step, updated_at FROM flows WHERE key = ?1";
pub const SELECT_EXPORT: &str = "SELECT f.state, c.def, c.ticket, f.flow, f.runtime FROM flows f LEFT JOIN flow_cold c ON c.flow = f.num WHERE f.key = ?1 AND f.state IS NOT NULL";
/// Keys of `FlowState` kept in the `flow_cold` row, not in `flows.state`.
pub const STATE_DEF_KEY: &str = "def";
pub const STATE_TICKET_KEY: &str = "ticket";
/// `legacy_documents.kind` of the original files of an imported flow.
pub const LEGACY_KIND_FLOW: &str = "flow";
/// Final flows last changed before `?1` whose detail is not purged yet, oldest first; `flows_purgeable` serves it.
pub const SELECT_PURGEABLE_FLOWS: &str = "SELECT repo, key FROM flows WHERE is_active = 0 AND detail_purged = 0 AND state IS NOT NULL AND updated_at GLOB '[0-9][0-9][0-9][0-9]-*' AND updated_at < ?1 ORDER BY updated_at LIMIT ?2";
/// Drops the frozen definition of a flow; its ticket snapshot stays.
pub const PURGE_FLOW_DEFINITION: &str =
    "UPDATE flow_cold SET def = NULL WHERE flow = (SELECT num FROM flows WHERE key = ?1)";
pub const DELETE_FLOW_JOURNAL: &str = "DELETE FROM flow_journal WHERE key = ?1";
pub const MARK_FLOW_PURGED: &str = "UPDATE flows SET detail_purged = 1 WHERE key = ?1";
pub const SELECT_FLOW_PURGED: &str = "SELECT detail_purged FROM flows WHERE key = ?1";
