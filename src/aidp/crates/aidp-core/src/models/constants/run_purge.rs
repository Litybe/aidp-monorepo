//! SQL and JSON keys of the purge of the detail of old final daemon runs and of old legacy imports.

use crate::models::constants::run_inputs::{
    INPUT_FEATURE, INPUT_JIRA_KEY, INPUT_ROUTE, INPUT_TARGET,
};

/// Final daemon runs ended before `?1` whose detail is not purged yet, oldest first; `runs_purgeable` serves it.
pub const SELECT_PURGEABLE_RUNS: &str = "SELECT num, run_id, run_dir, data, native, (SELECT request FROM run_cold WHERE run = runs.num) FROM runs WHERE is_final = 1 AND detail_purged = 0 AND native IS NOT NULL AND status IN ('done', 'failed', 'cancelled') AND ended_at_ms > 0 AND ended_at_ms < ?1 ORDER BY ended_at_ms LIMIT ?2";
/// Marks a run purged and bumps its revision and update instant so a cached copy refreshes.
pub const MARK_RUN_PURGED: &str = "UPDATE runs SET data = ?2, native = ?3, detail_purged = 1, revision = revision + 1, updated_at_ms = ?4 WHERE num = ?1 AND is_final = 1 AND detail_purged = 0";
/// Replaces the cold row of a purged run by its slim request and an empty cold state.
pub const SLIM_RUN_COLD: &str = "INSERT INTO run_cold (run, request, state) VALUES (?1, ?2, '{}') ON CONFLICT(run) DO UPDATE SET request = excluded.request, state = excluded.state";
pub const DELETE_RUN_JOURNAL: &str = "DELETE FROM transitions WHERE kind = ?2 AND entity = ?1";
pub const DELETE_STAGE_JOURNAL: &str =
    "DELETE FROM transitions WHERE kind = ?2 AND entity >= ?1 * ?3 AND entity < (?1 + 1) * ?3";
/// `RunState` keys dropped from a purged run; each only matters while the run can still change.
pub const PURGED_STATE_KEYS: [&str; 9] = [
    "stage_knowledge",
    "plan_schedules",
    "assumptions",
    "escalations",
    "guard_findings",
    "vault_leaks",
    "scope_violations",
    "loops",
    "gates",
];
/// Keys of each stage of a purged `RunState` that only the detail view reads.
pub const PURGED_STAGE_KEYS: [&str; 4] =
    ["summary", "follow_ups", "skills_not_loaded", "verification"];
/// Keys dropped from the daemon view of a purged run.
pub const PURGED_VIEW_KEYS: [&str; 2] = ["assumptions", "escalations"];
/// Launch request members a purged run keeps: the ticket, target and project the art gallery, doctor and memory catch-up
/// match on, and the provider, permission mode and headless flag the doctor copies into a follow-up run.
pub const KEPT_REQUEST_KEYS: [&str; 7] = [
    "projectId",
    "templateId",
    "ticket",
    "target",
    "provider",
    "permissionMode",
    "headless",
];
/// Key of the inputs of a launch request.
pub const REQUEST_INPUTS_KEY: &str = "inputs";
/// Inputs a purged run keeps: the art route, the ticket fallbacks (`feature`, `jira_key`) and the pull request references.
pub const KEPT_INPUT_KEYS: [&str; 6] = [
    INPUT_ROUTE,
    INPUT_FEATURE,
    INPUT_JIRA_KEY,
    "pr_number",
    "pr",
    INPUT_TARGET,
];
/// Key marking a purged run in its daemon view.
pub const VIEW_PURGED_KEY: &str = "detailPurged";
/// Key of the stages of a stored `RunState`.
pub const STATE_STAGES_KEY: &str = "stages";
/// Why a purged run refuses every action that needs its detail.
pub const DETAIL_PURGED_REFUSAL: &str =
    "the detail of this run was purged after its retention period";
/// Deletes up to `?2` legacy imports dated before `?1`, oldest first; rows with no positive date are never selected, `legacy_documents_purgeable` serves it.
pub const DELETE_OLD_LEGACY_DOCUMENTS: &str = "DELETE FROM legacy_documents WHERE (kind, key, name) IN (SELECT kind, key, name FROM legacy_documents WHERE imported_at_ms > 0 AND imported_at_ms < ?1 ORDER BY imported_at_ms LIMIT ?2)";
