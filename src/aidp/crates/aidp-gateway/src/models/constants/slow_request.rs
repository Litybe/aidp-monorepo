//! Threshold of the slow request log.

/// A request taking at least this many milliseconds is logged at warn level.
pub const SLOW_REQUEST_THRESHOLD_MS: u64 = 500;
