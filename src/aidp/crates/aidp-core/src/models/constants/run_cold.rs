//! Keys and SQL of the cold part of a run: what never changes after the launch.

/// `RunState` keys moved to the cold row; each is set when the run starts and read back on a full load.
pub const COLD_STATE_KEYS: [&str; 5] = [
    "inputs",
    "plan",
    "knowledge_graph",
    "knowledge_snapshot",
    "init_warnings",
];
/// Key of the launch request inside the daemon view.
pub const NATIVE_REQUEST_KEY: &str = "request";
/// Stored request text of a run without a daemon view.
pub const NO_REQUEST: &str = "null";
/// Stored cold state text of a run with nothing to keep cold.
pub const EMPTY_COLD_STATE: &str = "{}";
/// Writes the cold row of a run; the row is left alone when the request (if given) and the state are what it holds.
pub const UPSERT_RUN_COLD: &str = "INSERT INTO run_cold (run, request, state) SELECT num, COALESCE(?2, 'null'), ?3 FROM runs WHERE run_id = ?1 AND detail_purged = 0 \
ON CONFLICT(run) DO UPDATE SET request = COALESCE(?2, run_cold.request), state = excluded.state \
WHERE run_cold.request IS NOT COALESCE(?2, run_cold.request) OR run_cold.state IS NOT excluded.state";
/// The hot state document of a run with its cold request and cold state.
pub const SELECT_RUN_DATA_COLD: &str =
    "SELECT data, c.state FROM runs LEFT JOIN run_cold c ON c.run = runs.num WHERE run_id = ?1";
/// The hot state and view of a run with its cold request and cold state.
pub const SELECT_RUN_DATA_NATIVE_COLD: &str = "SELECT data, native, c.request, c.state FROM runs LEFT JOIN run_cold c ON c.run = runs.num WHERE run_id = ?1";
/// Full columns read back for a run, the cold request and state last.
pub const RUN_FULL_COLUMNS: &str = "run_id, data, native, status, is_final, revision, updated_at_ms, pixellab, pixellab_balance, c.request, c.state, detail_purged";
/// Summary columns read back for a run: no `data`, the cold request last.
pub const RUN_SUMMARY_COLUMNS: &str = "run_id, pipeline_id, repo, feature, status, is_final, revision, updated_at_ms, started_at, ended_at_ms, cost_usd, tokens_billable, vault_root, native, c.request, detail_purged";
/// Join of the run row with its cold row, for the listing queries.
pub const RUNS_WITH_COLD: &str = "runs LEFT JOIN run_cold c ON c.run = runs.num";
