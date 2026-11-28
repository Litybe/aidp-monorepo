//! Bounds of the process-wide cache of vector matrices.

use std::time::Duration;

/// How often the sweeper looks for idle matrices.
pub const SWEEP_INTERVAL: Duration = Duration::from_secs(60);
