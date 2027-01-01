use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

/// "Something changed" flag the frame pump sleeps on (no polling).
pub(super) struct Dirty {
    flag: AtomicBool,
    lock: Mutex<()>,
    wake: Condvar,
}

impl Dirty {
    pub(super) fn new() -> Arc<Dirty> {
        Arc::new(Dirty {
            flag: AtomicBool::new(true),
            lock: Mutex::new(()),
            wake: Condvar::new(),
        })
    }

    pub(super) fn set(&self) {
        self.flag.store(true, Ordering::Release);
        drop(self.lock.lock());
        self.wake.notify_all();
    }

    /// True once flagged (flag cleared); false after `timeout` without a flag.
    pub(super) fn wait(&self, timeout: Duration) -> bool {
        let Ok(g) = self.lock.lock() else {
            return false;
        };
        if !self.flag.load(Ordering::Acquire) {
            let _ = self.wake.wait_timeout(g, timeout);
        }
        self.flag.swap(false, Ordering::AcqRel)
    }
}
