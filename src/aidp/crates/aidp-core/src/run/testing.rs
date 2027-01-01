//! Helpers for tests that need a stored run without going through `init`.

use super::save_in;
use crate::models::run_record::NativeColumns;
use crate::models::run_state::RunState;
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
    let (database, _) = aidp_state::vault_binding::resolve_for_vault(anchor)?;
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
    let (database, _) = aidp_state::vault_binding::resolve_for_vault(anchor)?;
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
    let (database, _) =
        aidp_state::vault_binding::resolve_for_vault(anchor).expect("resolve the state database");
    let record = super::find(&database, run_id)
        .expect("query the run")
        .expect("the run is stored");
    serde_json::to_value(&record.state).expect("serialize the run state")
}

/// The daemon view `view_json` of a done run as the listing returns it after the run's detail was purged.
pub fn purged_view_json(view_json: &str) -> anyhow::Result<String> {
    let database = aidp_state::db::StateDb::open_in_memory()?;
    let run_id = serde_json::from_str::<serde_json::Value>(view_json)?["runId"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    let state = RunState {
        run_id,
        ..Default::default()
    };
    let columns = NativeColumns {
        status: "done".into(),
        is_final: true,
        ended_at: Some("2020-01-01T00:00:00Z".into()),
        json: view_json.to_string(),
    };
    save_in(&database, &state, Some(&columns))?;
    super::purge_details(&database, i64::MAX, 1)?;
    super::list_summaries(&database, &Default::default())?
        .into_iter()
        .find_map(|summary| summary.native)
        .ok_or_else(|| anyhow::anyhow!("the purged run has no view"))
}
