//! Limits on the automation runs that execute at once.

/// Most automation runs executing on their own thread at the same time.
pub const MAX_CONCURRENT_RUNS: usize = 16;
/// `skipped` reason of an `automation.skipped` event: the run limit is reached.
pub const SKIPPED_TOO_MANY_RUNS: &str = "too many runs";
/// `skipped` reason of an `automation.skipped` event: the automation already has a run in flight.
pub const SKIPPED_ALREADY_RUNNING: &str = "already running";
/// Longest chain of automations started by one another's events.
pub const MAX_EVENT_CHAIN_DEPTH: u32 = 3;
/// `skipped` reason of an `automation.skipped` event: the chain limit is reached.
pub const SKIPPED_CHAIN_TOO_DEEP: &str = "event chain too deep";
