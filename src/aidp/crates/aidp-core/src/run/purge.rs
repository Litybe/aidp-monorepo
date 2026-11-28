//! Drops the heavy detail of old final daemon runs; their rows, stage rows and cost columns stay.

use crate::models::constants::run_cold::NATIVE_REQUEST_KEY;
use crate::models::constants::run_purge::*;
use crate::models::constants::run_sql::{
    STAGE_JOURNAL_STRIDE, TRANSITION_KIND_RUN, TRANSITION_KIND_STAGE,
};
use crate::models::purged_run::PurgedRun;
use aidp_state::StateDb;
use rusqlite::params;
use serde_json::Value;

fn slim_state(text: &str) -> String {
    let Ok(Value::Object(mut state)) = serde_json::from_str::<Value>(text) else {
        return text.to_string();
    };
    for key in PURGED_STATE_KEYS {
        state.remove(key);
    }
    if let Some(Value::Array(stages)) = state.get_mut(STATE_STAGES_KEY) {
        for stage in stages.iter_mut().filter_map(Value::as_object_mut) {
            for key in PURGED_STAGE_KEYS {
                stage.remove(key);
            }
        }
    }
    Value::Object(state).to_string()
}

fn slim_view(text: &str) -> String {
    let Ok(Value::Object(mut view)) = serde_json::from_str::<Value>(text) else {
        return text.to_string();
    };
    for key in PURGED_VIEW_KEYS.into_iter().chain([NATIVE_REQUEST_KEY]) {
        view.remove(key);
    }
    if let Some(Value::Array(stages)) = view.get_mut(VIEW_STAGES_KEY) {
        for stage in stages.iter_mut().filter_map(Value::as_object_mut) {
            stage.remove(VIEW_STAGE_SIGNALS_KEY);
        }
    }
    view.insert(VIEW_PURGED_KEY.to_string(), Value::Bool(true));
    Value::Object(view).to_string()
}

/// Purges up to `limit` final daemon runs that ended before `cutoff_ms`, oldest first: the cold row, the
/// journal rows and the bodies of the state document and the view that only the detail uses.
pub fn purge_details(
    database: &StateDb,
    cutoff_ms: i64,
    limit: usize,
) -> anyhow::Result<Vec<PurgedRun>> {
    database.write(|transaction| {
        let rows: Vec<(i64, String, String, String, Option<String>)> = {
            let mut select = transaction.prepare_cached(SELECT_PURGEABLE_RUNS)?;
            let rows = select
                .query_map(params![cutoff_ms, limit as i64], |row| {
                    Ok((
                        row.get(0)?,
                        row.get(1)?,
                        row.get(2)?,
                        row.get(3)?,
                        row.get(4)?,
                    ))
                })?
                .collect::<Result<Vec<_>, _>>()?;
            rows
        };
        let mut purged = Vec::new();
        for (num, run_id, run_dir, data, native) in rows {
            transaction.execute(
                MARK_RUN_PURGED,
                params![num, slim_state(&data), native.as_deref().map(slim_view)],
            )?;
            transaction.execute(DELETE_RUN_COLD, [num])?;
            transaction.execute(DELETE_RUN_JOURNAL, params![num, TRANSITION_KIND_RUN])?;
            transaction.execute(
                DELETE_STAGE_JOURNAL,
                params![num, TRANSITION_KIND_STAGE, STAGE_JOURNAL_STRIDE],
            )?;
            purged.push(PurgedRun { run_id, run_dir });
        }
        Ok(purged)
    })
}

/// Deletes up to `limit` original legacy file texts imported before `cutoff_ms`; nothing reads them after the import.
pub fn purge_legacy_documents(
    database: &StateDb,
    cutoff_ms: i64,
    limit: usize,
) -> anyhow::Result<usize> {
    database.write(|transaction| {
        Ok(transaction.execute(
            DELETE_OLD_LEGACY_DOCUMENTS,
            params![cutoff_ms, limit as i64],
        )?)
    })
}

#[cfg(test)]
#[path = "../../tests/unit/run_purge_tests.rs"]
mod tests;
