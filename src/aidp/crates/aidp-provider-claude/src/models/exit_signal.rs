use std::sync::{Condvar, Mutex};

use aidp_agents::ExitReason;

/// Lets `wait` block until the pump thread records how the agent ended.
pub struct ExitSignal {
    pub reason: Mutex<Option<ExitReason>>,
    pub ended: Condvar,
}
