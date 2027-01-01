//! Unity status of a project: the process listing cache over the `aidp-unity` status reads.

use aidp_gateway_base::swr_cache::SwrCache;
use std::convert::Infallible;
use std::sync::Arc;
use std::time::Duration;

use aidp_unity::models::UnityProcess;
use aidp_unity::status::ProcessSource;

/// A process listing reused for [`PROCESS_CACHE_TTL`]; an older one is answered at once while
/// a background thread lists the processes again.
pub struct CachedProcesses {
    source: Arc<dyn ProcessSource>,
    cache: SwrCache<(), Vec<UnityProcess>>,
}

impl CachedProcesses {
    pub fn new(source: Box<dyn ProcessSource>, ttl: Duration) -> Self {
        CachedProcesses {
            source: Arc::from(source),
            cache: SwrCache::new(ttl),
        }
    }

    pub fn list(&self) -> Vec<UnityProcess> {
        let source = Arc::clone(&self.source);
        self.cache
            .get((), move || Ok::<_, Infallible>(source.unity_processes()))
            .unwrap_or_default()
    }
}

#[cfg(test)]
#[path = "../tests/unit/unity_status_tests.rs"]
mod tests;
