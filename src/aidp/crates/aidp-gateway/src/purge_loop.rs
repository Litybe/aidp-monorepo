//! Resident loop purging the detail of old final entities after recovery, in short batches, once a day.

use crate::models::constants::session_sql::SESSION_PURGE_BATCH;
use crate::models::purge_timing::PurgeTiming;
use crate::shutdown::Shutdown;
use std::sync::Arc;
use std::thread::JoinHandle;

/// One purge: removes one batch and returns how many rows it purged.
pub type PurgeStep = Box<dyn Fn() -> usize + Send + Sync>;

/// Runs every step until it purges less than a full batch, pausing between batches; returns the rows purged.
pub fn run_pass(steps: &[PurgeStep], timing: &PurgeTiming, shutdown: &Shutdown) -> usize {
    let mut total = 0;
    for step in steps {
        while !shutdown.is_set() {
            let purged = step();
            total += purged;
            if purged < SESSION_PURGE_BATCH
                || !crate::runs::sleep_unless_stopped(shutdown, timing.batch_pause)
            {
                break;
            }
        }
    }
    total
}

/// Starts the loop: a first pass after `first_delay`, then one every `period`; stops at `shutdown`.
pub fn spawn(
    steps: Vec<PurgeStep>,
    timing: PurgeTiming,
    shutdown: Arc<Shutdown>,
) -> JoinHandle<()> {
    std::thread::spawn(move || {
        let _loop = crate::threads::enter_loop(crate::threads::PURGE_DETAILS);
        if !crate::runs::sleep_unless_stopped(&shutdown, timing.first_delay) {
            return;
        }
        loop {
            crate::threads::guarded(crate::threads::PURGE_DETAILS, || {
                run_pass(&steps, &timing, &shutdown)
            });
            if !crate::runs::sleep_unless_stopped(&shutdown, timing.period) {
                return;
            }
        }
    })
}

#[cfg(test)]
#[path = "../tests/unit/purge_loop_tests.rs"]
mod tests;
