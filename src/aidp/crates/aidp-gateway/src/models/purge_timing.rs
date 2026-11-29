use crate::models::constants::purge_loop::{BATCH_PAUSE, FIRST_DELAY, PASS_PERIOD};
use std::time::Duration;

/// When the purge loop starts, waits between batches and repeats.
#[derive(Debug, Clone, Copy)]
pub struct PurgeTiming {
    pub first_delay: Duration,
    pub batch_pause: Duration,
    pub period: Duration,
}

impl Default for PurgeTiming {
    fn default() -> Self {
        PurgeTiming {
            first_delay: FIRST_DELAY,
            batch_pause: BATCH_PAUSE,
            period: PASS_PERIOD,
        }
    }
}
