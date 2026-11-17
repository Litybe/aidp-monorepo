//! Helpers for tests that need a stored run without going through `init`.

use super::{save_in, RunState};
use crate::models::run_record::NativeColumns;
use std::path::Path;

/// Stores the run described by `state_json` (a legacy state document, possibly partial) with
/// `run_dir` as its run directory, in the database serving that directory.
pub fn seed_state_json(run_dir: &Path, state_json: &str) -> anyhow::Result<RunState> {
    let mut state: RunState = serde_json::from_str(state_json)?;
    state.run_dir = run_dir.to_path_buf();
    seed_state(run_dir, &state)
}

/// Stores the run described by `state_json` exactly as given, in the database serving `anchor`.
pub fn seed_state_in(anchor: &Path, state_json: &str) -> anyhow::Result<RunState> {
    let state: RunState = serde_json::from_str(state_json)?;
    seed_state(anchor, &state)
}

fn seed_state(anchor: &Path, state: &RunState) -> anyhow::Result<RunState> {
    let (database, _) = aidp_state::resolve_for_vault(anchor)?;
    save_in(&database, state, None)?;
    Ok(state.clone())
}

/// Stores `state` and a daemon view `view_json` whose `status` column is `status`.
pub fn seed_native(
    anchor: &Path,
    state: &RunState,
    status: &str,
    is_final: bool,
    view_json: &str,
) -> anyhow::Result<()> {
    let (database, _) = aidp_state::resolve_for_vault(anchor)?;
    let columns = NativeColumns {
        status: status.to_string(),
        is_final,
        ended_at: serde_json::from_str::<serde_json::Value>(view_json)
            .ok()
            .and_then(|view| view["endedAt"].as_str().map(str::to_string)),
        json: view_json.to_string(),
    };
    save_in(&database, state, Some(&columns))
}

/// The stored state of `run_id` as JSON, from the database serving `anchor`.
pub fn stored_state_json(anchor: &Path, run_id: &str) -> serde_json::Value {
    let (database, _) = aidp_state::resolve_for_vault(anchor).expect("resolve the state database");
    let record = super::find(&database, run_id)
        .expect("query the run")
        .expect("the run is stored");
    serde_json::to_value(&record.state).expect("serialize the run state")
}
