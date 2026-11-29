//! Timing of the resident loop that purges old detail.

use std::time::Duration;

/// Wait after the daemon is up before the first pass, so recovery owns the disk first.
pub const FIRST_DELAY: Duration = Duration::from_secs(60);
/// Pause between two batches of one pass, so live traffic gets the database and the disk.
pub const BATCH_PAUSE: Duration = Duration::from_secs(1);
/// Time between two passes.
pub const PASS_PERIOD: Duration = Duration::from_secs(24 * 60 * 60);
