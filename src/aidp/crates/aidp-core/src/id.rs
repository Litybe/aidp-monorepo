//! The one substitutable point of contact with run-id generation.

use crate::clock::Clock;
use crate::models::port::SharedPort;

/// Length of a run id.
pub const RUN_ID_LEN: usize = 20;

/// Produces a run id from a [`Clock`].
pub trait IdGen: SharedPort {
    /// A fresh run id, e.g. `20260101-000000-1a2b`.
    fn new_run_id(&self, clock: &dyn Clock) -> String;
}

/// The real generator: reproduces the legacy `run::new_run_id` algorithm —
/// a `YYYYMMDD-HHMMSS` timestamp from the clock, plus a 4-hex-digit suffix
/// from the low 16 bits of the clock's current nanoseconds.
pub struct SystemIdGen;

impl IdGen for SystemIdGen {
    fn new_run_id(&self, clock: &dyn Clock) -> String {
        let now = clock.now_utc();
        let ts = now.format("%Y%m%d-%H%M%S");
        let rand = format!("{:04x}", now.timestamp_subsec_nanos() & 0xffff);
        format!("{ts}-{rand}")
    }
}

/// Whether `text` is exactly an id of this shape: `YYYYMMDD-HHMMSS-<4 hex digits>`.
pub fn is_run_id(text: &str) -> bool {
    text.len() == RUN_ID_LEN
        && text.bytes().enumerate().all(|(at, byte)| match at {
            8 | 15 => byte == b'-',
            16.. => byte.is_ascii_hexdigit(),
            _ => byte.is_ascii_digit(),
        })
}

/// A fixed id generator for tests: every call returns the same string.
#[derive(Clone, Debug)]
pub struct FixedIdGen(pub String);

impl IdGen for FixedIdGen {
    fn new_run_id(&self, _clock: &dyn Clock) -> String {
        self.0.clone()
    }
}

#[cfg(test)]
#[path = "../tests/unit/id_tests.rs"]
mod tests;
