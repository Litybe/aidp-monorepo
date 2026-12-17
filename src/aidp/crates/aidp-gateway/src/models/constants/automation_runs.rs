//! Limits on the automation runs that execute at once.

/// Most automation runs executing on their own thread at the same time.
pub const MAX_CONCURRENT_RUNS: usize = 16;
/// `skipped` reason of an `automation.skipped` event: the run limit is reached.
pub const SKIPPED_TOO_MANY_RUNS: &str = "too many runs";
