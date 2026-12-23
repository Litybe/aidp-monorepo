//! Names of the stale-while-revalidate caches.

use std::time::Duration;

/// Name of the background thread refreshing a stale cache entry.
pub const REFRESH_THREAD_NAME: &str = "swr-refresh";
/// An entry not refreshed for this many TTLs (and at least [`EVICT_MIN_AGE`]) is dropped.
pub const EVICT_AFTER_TTLS: u32 = 8;
/// Shortest age at which an unrefreshed entry may be dropped.
pub const EVICT_MIN_AGE: Duration = Duration::from_secs(300);
/// Entry count above which a store looks for entries to drop.
pub const SWEEP_ABOVE_ENTRIES: usize = 32;
/// Most entries a cache keeps; storing one more drops the stalest.
pub const MAX_ENTRIES: usize =
    aidp_core::models::constants::settings_caches::DEFAULT_SWR_MAX_ENTRIES;
/// Distance used as a deadline when the requested wait does not fit an `Instant`.
pub const FAR_FUTURE: Duration = Duration::from_secs(100 * 365 * 24 * 3600);
/// Most scans of finished art runs kept by the art gallery.
pub const MAX_ART_SCANS: usize = 256;
