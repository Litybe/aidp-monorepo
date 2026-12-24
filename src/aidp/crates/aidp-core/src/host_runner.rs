//! The runner of the code that receives none: the system one, unless a test installed another.

use crate::process_runner::{OsProcessRunner, ProcessRunner};
use std::sync::{Arc, Mutex, MutexGuard};

type Slot = Option<Arc<dyn ProcessRunner>>;

static INSTALLED: Mutex<Slot> = Mutex::new(None);

fn slot() -> MutexGuard<'static, Slot> {
    INSTALLED
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Puts the previous runner back when dropped.
pub struct RunnerGuard {
    previous: Slot,
}

impl Drop for RunnerGuard {
    fn drop(&mut self) {
        *slot() = self.previous.take();
    }
}

/// Makes `runner` the one of the whole process, server threads included, until the guard drops.
pub fn install(runner: Arc<dyn ProcessRunner>) -> RunnerGuard {
    RunnerGuard {
        previous: slot().replace(runner),
    }
}

/// The installed runner, if any.
pub fn installed() -> Option<Arc<dyn ProcessRunner>> {
    slot().clone()
}

/// The installed runner, else the system one.
pub fn current() -> Arc<dyn ProcessRunner> {
    installed().unwrap_or_else(|| Arc::new(OsProcessRunner))
}
