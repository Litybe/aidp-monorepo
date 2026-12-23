//! Context window sizes of the session stream.

pub const DEFAULT_CONTEXT_WINDOW: u64 = 200_000;
pub const EXTENDED_CONTEXT_WINDOW: u64 = 1_000_000;
/// Model name fragments that select the extended window; any other model gets the default.
pub const EXTENDED_CONTEXT_MARKERS: &[&str] = &["[1m]", "-1m"];
