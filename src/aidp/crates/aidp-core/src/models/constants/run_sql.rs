//! SQL and `meta` keys of the run tables.

/// `meta` row prefix marking a run tree as imported; the key ends with the tree path.
pub const META_RUNS_IMPORTED_PREFIX: &str =
    aidp_state::models::constants::plain_path::META_RUNS_IMPORTED_PREFIX;
/// `meta` row prefix holding the JSON report of one run import.
pub const META_RUNS_REPORT_PREFIX: &str =
    aidp_state::models::constants::plain_path::META_RUNS_REPORT_PREFIX;
/// `meta` key prefix of the progress of a run import that did not finish.
pub const META_RUNS_PROGRESS_PREFIX: &str =
    aidp_state::models::constants::plain_path::META_RUNS_PROGRESS_PREFIX;
/// Importer kind recorded when the run import is given up.
pub const IMPORT_KIND_RUNS: &str = aidp_state::models::constants::plain_path::IMPORT_KIND_RUNS;
/// Legacy run state file, read only by the import.
pub const LEGACY_RUN_STATE_FILE: &str = "run-state.json";
/// Legacy native view file, read only by the import.
pub const LEGACY_NATIVE_RUN_FILE: &str = "native-run.json";
/// Legacy per-run directory of a repo layout inside a workspace.
pub const LEGACY_WORKSPACE_PIPELINES: &str = ".aidp/pipelines";
/// Deepest nesting below `Pipelines/` that holds a run (`<repo>/<feature>/<run_id>`).
pub const IMPORT_MAX_DEPTH: usize = 4;
/// Native status written for a run row with no daemon view.
pub const STATUS_FINAL_DONE: &str = "done";
/// Native status written for a failed run row with no daemon view.
pub const STATUS_FINAL_FAILED: &str = "failed";

/// Columns read back for a run.
pub const RUN_COLUMNS: &str =
    "run_id, data, native, status, is_final, revision, updated_at_ms, pixellab, pixellab_balance";

pub const UPSERT_RUN: &str = "INSERT INTO runs (run_id, pipeline_id, repo, feature, mode, route_input, run_dir, workspace_root, vault_root, status, is_final, workflow_run_id, started_at, started_at_ms, updated_at_ms, ended_at_ms, revision, cost_usd, tokens_billable, data, native) \
VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, 1, ?17, ?18, ?19, ?20) \
ON CONFLICT(run_id) DO UPDATE SET pipeline_id = excluded.pipeline_id, repo = excluded.repo, feature = excluded.feature, mode = excluded.mode, route_input = excluded.route_input, run_dir = excluded.run_dir, workspace_root = excluded.workspace_root, vault_root = excluded.vault_root, status = excluded.status, is_final = excluded.is_final, workflow_run_id = excluded.workflow_run_id, started_at = excluded.started_at, started_at_ms = excluded.started_at_ms, updated_at_ms = excluded.updated_at_ms, ended_at_ms = excluded.ended_at_ms, revision = runs.revision + 1, cost_usd = excluded.cost_usd, tokens_billable = excluded.tokens_billable, data = excluded.data, native = COALESCE(excluded.native, runs.native)";
/// What a stored native view fixed: status, finality, end instant and whether a view exists.
pub const SELECT_NATIVE_STATUS: &str =
    "SELECT status, is_final, ended_at_ms, native IS NOT NULL FROM runs WHERE run_id = ?1";
/// Runs whose Pixellab usage was never recorded: their id and directory.
pub const SELECT_PIXELLAB_MISSING: &str =
    "SELECT run_id, run_dir FROM runs WHERE pixellab IS NULL AND pixellab_balance IS NULL ORDER BY started_at_ms";
pub const DELETE_RUN_STAGE: &str = "DELETE FROM run_stages WHERE run_id = ?1 AND stage = ?2";
pub const SELECT_RUN_STAGE_ROWS: &str = "SELECT run_id, position, stage, status, started_at, finished_at, duration_ms, tokens_used, model, agent_type, bucket, source, input_tokens, output_tokens, cache_creation_tokens, cache_read_tokens, cost_usd, pricing_version, tool_calls FROM run_stages WHERE run_id = ?1";
/// Columns `SELECT_RUN_STAGE_ROWS` returns.
pub const STAGE_COLUMNS: usize = 19;
/// Column of a stage row that holds the stage name.
pub const STAGE_NAME_COLUMN: usize = 2;
/// `kind` of the journal rows written for native runs.
pub const TRANSITION_KIND_RUN: i64 = 2;
/// `kind` of the journal rows written for the stage rows of native runs.
pub const TRANSITION_KIND_STAGE: i64 = 3;
/// Journal entities a run reserves for its stage rows: the entity is `num * STRIDE + row index`.
pub const STAGE_JOURNAL_STRIDE: i64 = 1_048_576;
/// Run journal rows use the run `num` itself as the entity.
pub const RUN_JOURNAL_STRIDE: i64 = 1;
pub const INSERT_RUN_TRANSITION: &str = "INSERT INTO transitions (kind, entity, seq, event, to_state, at_ms) \
SELECT ?1, runs.num * ?3 + ?2, COALESCE((SELECT MAX(seq) FROM transitions WHERE kind = ?1 AND entity = runs.num * ?3 + ?2), 0) + 1, ?5, ?6, ?7 FROM runs WHERE run_id = ?4";
pub const UPSERT_RUN_STAGE: &str = "INSERT INTO run_stages (run_id, position, stage, status, started_at, finished_at, duration_ms, tokens_used, model, agent_type, bucket, source, input_tokens, output_tokens, cache_creation_tokens, cache_read_tokens, cost_usd, pricing_version, tool_calls) \
VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19) \
ON CONFLICT(run_id, stage) DO UPDATE SET position = excluded.position, status = excluded.status, started_at = excluded.started_at, finished_at = excluded.finished_at, duration_ms = excluded.duration_ms, tokens_used = excluded.tokens_used, model = excluded.model, agent_type = excluded.agent_type, bucket = excluded.bucket, source = excluded.source, input_tokens = excluded.input_tokens, output_tokens = excluded.output_tokens, cache_creation_tokens = excluded.cache_creation_tokens, cache_read_tokens = excluded.cache_read_tokens, cost_usd = excluded.cost_usd, pricing_version = excluded.pricing_version, tool_calls = excluded.tool_calls";
pub const RUN_EXISTS: &str = "SELECT COUNT(*) FROM runs WHERE run_id = ?1";
pub const SELECT_REVISION: &str = "SELECT revision FROM runs WHERE run_id = ?1";
pub const SET_PIXELLAB: &str =
    "UPDATE runs SET pixellab = ?2, pixellab_balance = ?3 WHERE run_id = ?1";
/// Marks an imported final run as already reported by the unsettled listing.
pub const MARK_SETTLED_SEEN: &str =
    "UPDATE runs SET settled_seen = 1 WHERE run_id = ?1 AND is_final = 1";
/// Rows the unsettled listing returns: daemon runs not final, or final and not yet reported.
pub const UNSETTLED_CLAUSE: &str = "native IS NOT NULL AND (is_final = 0 OR settled_seen = 0)";
/// Marks final runs of a listing as reported.
pub const MARK_REPORTED: &str = "UPDATE runs SET settled_seen = 1 WHERE run_id = ?1";
/// The stored state document of a run.
pub const SELECT_RUN_DATA: &str = "SELECT data FROM runs WHERE run_id = ?1";
/// `legacy_documents.kind` of the original files of an imported run.
pub const LEGACY_KIND_RUN: &str = "run";
/// Keeps the original text of a legacy file next to the row imported from it.
pub const RECORD_LEGACY_DOCUMENT: &str = "INSERT OR REPLACE INTO legacy_documents (kind, key, name, text, imported_at_ms) VALUES (?1, ?2, ?3, ?4, ?5)";
/// The stored state document and daemon view of a run.
pub const SELECT_RUN_DATA_AND_NATIVE: &str = "SELECT data, native FROM runs WHERE run_id = ?1";
