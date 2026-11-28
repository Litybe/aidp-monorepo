//! SQL and JSON keys of the purge of the detail of old final daemon runs.

/// Final daemon runs ended before `?1` whose detail is not purged yet, oldest first; `runs_purgeable` serves it.
pub const SELECT_PURGEABLE_RUNS: &str = "SELECT num, run_id, run_dir, data, native FROM runs WHERE is_final = 1 AND detail_purged = 0 AND native IS NOT NULL AND status IN ('done', 'failed', 'cancelled') AND ended_at_ms > 0 AND ended_at_ms < ?1 ORDER BY ended_at_ms LIMIT ?2";
pub const MARK_RUN_PURGED: &str =
    "UPDATE runs SET data = ?2, native = ?3, detail_purged = 1 WHERE num = ?1";
pub const DELETE_RUN_COLD: &str = "DELETE FROM run_cold WHERE run = ?1";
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
/// Key of the stage rows of the daemon view.
pub const VIEW_STAGES_KEY: &str = "stages";
/// Key of a stage row of the daemon view that carries the accepted reply signals.
pub const VIEW_STAGE_SIGNALS_KEY: &str = "signals";
/// Key marking a purged run in its daemon view.
pub const VIEW_PURGED_KEY: &str = "detailPurged";
/// Key of the stages of a stored `RunState`.
pub const STATE_STAGES_KEY: &str = "stages";
/// Why a purged run refuses every action that needs its detail.
pub const DETAIL_PURGED_REFUSAL: &str =
    "the detail of this run was purged after its retention period";
