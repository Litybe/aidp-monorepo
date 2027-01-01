use std::sync::{Condvar, Mutex};

use aidp_agents::ExitReason;
use aidp_util::sync::{lock, recover};

/// Lets `wait` block until the session records how the agent ended.
#[derive(Default)]
pub struct ExitSignal {
    pub reason: Mutex<Option<ExitReason>>,
    pub ended: Condvar,
}

impl ExitSignal {
    /// Records how the agent ended and wakes every waiter.
    pub fn set(&self, reason: ExitReason) {
        *lock(&self.reason) = Some(reason);
        self.ended.notify_all();
    }

    /// Blocks until the end is recorded.
    pub fn wait(&self) -> ExitReason {
        let mut guard = lock(&self.reason);
        loop {
            if let Some(reason) = *guard {
                return reason;
            }
            guard = recover(self.ended.wait(guard));
        }
    }
}
