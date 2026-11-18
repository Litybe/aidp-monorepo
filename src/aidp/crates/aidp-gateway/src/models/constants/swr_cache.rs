//! Names of the stale-while-revalidate caches.

use std::time::Duration;

/// Name of the background thread refreshing a stale cache entry.
pub const REFRESH_THREAD_NAME: &str = "swr-refresh";
/// Age after which `GET /api/worktrees` refreshes its rows.
pub const WORKTREES_TTL: Duration = Duration::from_secs(20);
/// Age after which `GET /api/tickets/:key/pr` refreshes its answer; not below the PR status TTL.
pub const TICKET_PR_TTL: Duration = Duration::from_secs(30);
/// Age after which a catalogue read is refreshed.
pub const CATALOG_TTL: Duration = Duration::from_secs(30);
/// Age after which a memory listing is refreshed.
pub const MEMORY_TTL: Duration = Duration::from_secs(10);
/// An entry not refreshed for this many TTLs (and at least [`EVICT_MIN_AGE`]) is dropped.
pub const EVICT_AFTER_TTLS: u32 = 8;
/// Shortest age at which an unrefreshed entry may be dropped.
pub const EVICT_MIN_AGE: Duration = Duration::from_secs(300);
/// Entry count above which a store looks for entries to drop.
pub const SWEEP_ABOVE_ENTRIES: usize = 32;
/// Most entries a cache keeps; storing one more drops the stalest.
pub const MAX_ENTRIES: usize = 256;
/// Most scans of finished art runs kept by the art gallery.
pub const MAX_ART_SCANS: usize = 256;
