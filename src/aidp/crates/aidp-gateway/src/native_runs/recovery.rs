//! Restart recovery: a done stage is never replayed, a stage that was running is
//! relaunched once with a resume instruction, a gate that was pending stays pending.

use super::state::RunStore;
use super::NativeRunManager;
use crate::models::enums::native_run_status::NativeRunStatus;
use std::sync::Arc;
use tracing::warn;

/// True for a status a restart picks up again; a paused run waits for a human, a final one is over.
pub fn is_resumable(status: NativeRunStatus) -> bool {
    matches!(
        status,
        NativeRunStatus::Pending | NativeRunStatus::Running | NativeRunStatus::WaitingGate
    )
}

/// Reloads every run that was executing when the daemon stopped and starts it again.
/// Call once at daemon start. Returns how many runs were resumed.
pub fn resume_all(manager: &Arc<NativeRunManager>) -> usize {
    let mut resumed = 0;
    let Ok(database) = manager.deps().database() else {
        return 0;
    };
    let open = match aidp_core::run::list_summaries(
        &database,
        &aidp_core::models::run_record::RunFilter {
            only_open: true,
            with_native: true,
            ..Default::default()
        },
    ) {
        Ok(open) => open,
        Err(error) => {
            warn!(%error, "native runs not listed for resume");
            return 0;
        }
    };
    for record in open {
        let run_id = record.run_id;
        let store = match RunStore::open(&database, &run_id) {
            Ok(store) => store,
            Err(error) => {
                warn!(run = %run_id, %error, "native run not reloaded");
                continue;
            }
        };
        if !is_resumable(store.status()) {
            continue;
        }
        if let Err(error) = store.prepare_resume() {
            warn!(run = %run_id, %error, "native run not prepared for resume");
            continue;
        }
        match manager.adopt(Arc::new(store)) {
            Ok(()) => resumed += 1,
            Err(error) => warn!(run = %run_id, %error, "native run not resumed"),
        }
    }
    resumed
}
