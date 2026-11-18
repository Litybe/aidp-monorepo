//! Bounds of the process-wide cache of vector matrices.

use std::time::Duration;

/// A matrix not used for this long is dropped, so an idle daemon holds no vectors.
pub const IDLE_TTL: Duration = Duration::from_secs(10 * 60);
/// How often the sweeper looks for idle matrices.
pub const SWEEP_INTERVAL: Duration = Duration::from_secs(60);
/// Most matrices kept at once; loading one more drops the least recently used.
pub const MAX_CACHED_MATRICES: usize = 4;
/// Most bytes the cached matrices may hold together; the least recently used go first.
pub const MAX_CACHED_BYTES: usize = 256 * 1024 * 1024;
