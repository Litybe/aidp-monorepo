use std::sync::atomic::{AtomicBool, Ordering};

/// The claim on a one-at-a-time background pass: dropping it, also on a panic, releases the flag.
#[derive(Debug)]
pub struct PassGuard(&'static AtomicBool);

impl PassGuard {
    /// `None` while another pass holds `flag`.
    pub fn claim(flag: &'static AtomicBool) -> Option<Self> {
        (!flag.swap(true, Ordering::SeqCst)).then(|| Self(flag))
    }
}

impl Drop for PassGuard {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}
