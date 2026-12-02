use std::sync::{Condvar, Mutex};

use aidp_agents::ExitReason;

/// Lets `wait` block until the session records how the agent ended.
#[derive(Default)]
pub struct ExitSignal {
    pub reason: Mutex<Option<ExitReason>>,
    pub ended: Condvar,
}
