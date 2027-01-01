//! A keyed cache that answers the last value at once and refreshes it on a background thread
//! once it is older than its TTL. Only the first read of a key waits for the computation.

use crate::models::constants::swr_cache::{
    EVICT_AFTER_TTLS, EVICT_MIN_AGE, FAR_FUTURE, REFRESH_THREAD_NAME, SWEEP_ABOVE_ENTRIES,
};
use crate::threads::guarded;
use aidp_core::models::constants::settings_caches::DEFAULT_SWR_MAX_ENTRIES as MAX_ENTRIES;
use aidp_core::settings::current;
use aidp_util::sync::{lock, try_lock};
use std::collections::HashMap;
use std::hash::Hash;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The instant `wait` from now; a wait too large for an `Instant` gives a far-future one.
pub fn deadline_after(wait: Duration) -> Instant {
    let now = Instant::now();
    now.checked_add(wait)
        .or_else(|| now.checked_add(FAR_FUTURE))
        .unwrap_or(now)
}

struct Entry<V> {
    value: V,
    stored_at: Instant,
    refreshing: bool,
}

enum Lookup<V> {
    Fresh(V),
    Stale(V),
    Refresh(V),
    Missing,
}

/// When entries are dropped: after `evict_after`, above `sweep_above` entries, and over `max_entries`.
#[derive(Debug, Clone, Copy)]
pub struct EvictionLimits {
    pub evict_after: Duration,
    pub sweep_above: usize,
    pub max_entries: usize,
}

struct Shared<K, V> {
    ttl: Duration,
    live_ttl: Option<fn() -> Duration>,
    limits: EvictionLimits,
    entries: Mutex<HashMap<K, Entry<V>>>,
    flights: Mutex<HashMap<K, Arc<Mutex<()>>>>,
    generation: AtomicU64,
}

/// Stale-while-revalidate cache; cloning shares the entries.
pub struct SwrCache<K, V> {
    shared: Arc<Shared<K, V>>,
}

impl<K, V> Clone for SwrCache<K, V> {
    fn clone(&self) -> Self {
        SwrCache {
            shared: Arc::clone(&self.shared),
        }
    }
}

impl<K, V> SwrCache<K, V>
where
    K: Hash + Eq + Clone + Send + 'static,
    V: Clone + Send + 'static,
{
    pub fn new(ttl: Duration) -> Self {
        Self::with_limits(
            ttl,
            EvictionLimits {
                evict_after: ttl.saturating_mul(EVICT_AFTER_TTLS).max(EVICT_MIN_AGE),
                sweep_above: SWEEP_ABOVE_ENTRIES,
                max_entries: MAX_ENTRIES,
            },
        )
    }

    /// A cache whose TTL and entry cap are read from the settings at each use.
    pub fn live(ttl: fn() -> Duration) -> Self {
        let mut cache = Self::new(ttl());
        if let Some(shared) = Arc::get_mut(&mut cache.shared) {
            shared.live_ttl = Some(ttl);
        }
        cache
    }

    fn ttl(&self) -> Duration {
        self.shared.live_ttl.map_or(self.shared.ttl, |ttl| ttl())
    }

    fn limits(&self) -> EvictionLimits {
        match self.shared.live_ttl {
            Some(ttl) => EvictionLimits {
                evict_after: ttl().saturating_mul(EVICT_AFTER_TTLS).max(EVICT_MIN_AGE),
                sweep_above: SWEEP_ABOVE_ENTRIES,
                max_entries: current().caches.swr_max_entries(),
            },
            None => self.shared.limits,
        }
    }

    /// A cache with its own eviction limits.
    pub fn with_limits(ttl: Duration, limits: EvictionLimits) -> Self {
        SwrCache {
            shared: Arc::new(Shared {
                ttl,
                live_ttl: None,
                limits,
                entries: Mutex::new(HashMap::new()),
                flights: Mutex::new(HashMap::new()),
                generation: AtomicU64::new(0),
            }),
        }
    }

    fn lookup(&self, key: &K) -> Lookup<V> {
        let mut entries = lock(&self.shared.entries);
        match entries.get_mut(key) {
            None => Lookup::Missing,
            Some(entry) if entry.stored_at.elapsed() < self.ttl() => {
                Lookup::Fresh(entry.value.clone())
            }
            Some(entry) if entry.refreshing => Lookup::Stale(entry.value.clone()),
            Some(entry) => {
                entry.refreshing = true;
                Lookup::Refresh(entry.value.clone())
            }
        }
    }

    fn generation(&self) -> u64 {
        self.shared.generation.load(Ordering::SeqCst)
    }

    /// Stores a value as of `stored_at`, unless the cache was cleared since `generation`.
    fn store_if_current(&self, key: K, value: V, generation: u64, stored_at: Instant) {
        let mut entries = lock(&self.shared.entries);
        if self.generation() != generation {
            return;
        }
        entries.insert(
            key.clone(),
            Entry {
                value,
                stored_at,
                refreshing: false,
            },
        );
        self.prune(&mut entries, &key);
    }

    /// Drops the entries nobody refreshed for several TTLs, then the stalest ones over the cap;
    /// `keep` (the entry just stored) stays. Does nothing while the cache is small.
    fn prune(&self, entries: &mut HashMap<K, Entry<V>>, keep: &K) {
        let limits = self.limits();
        if entries.len() <= limits.sweep_above {
            return;
        }
        entries.retain(|key, entry| {
            key == keep || entry.refreshing || entry.stored_at.elapsed() < limits.evict_after
        });
        let excess = entries.len().saturating_sub(limits.max_entries);
        if excess == 0 {
            return;
        }
        let mut aged: Vec<(Instant, K)> = entries
            .iter()
            .filter(|(key, _)| *key != keep)
            .map(|(key, entry)| (entry.stored_at, key.clone()))
            .collect();
        aged.sort_by_key(|(stored_at, _)| *stored_at);
        for (_, key) in aged.into_iter().take(excess) {
            entries.remove(&key);
        }
    }

    /// Entries held, for tests.
    pub fn len(&self) -> usize {
        lock(&self.shared.entries).len()
    }

    /// Whether nothing is held.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    fn end_refresh(&self, key: &K, generation: u64, result: Option<V>) {
        match result {
            Some(value) => self.store_if_current(key.clone(), value, generation, Instant::now()),
            None => {
                if self.generation() != generation {
                    return;
                }
                if let Some(entry) = lock(&self.shared.entries).get_mut(key) {
                    entry.refreshing = false;
                    entry.stored_at = Instant::now();
                }
            }
        }
    }

    fn spawn_refresh<E>(
        &self,
        key: K,
        compute: impl FnOnce() -> Result<V, E> + Send + 'static,
    ) -> bool {
        let cache = self.clone();
        let generation = self.generation();
        let thread_key = key;
        std::thread::Builder::new()
            .name(REFRESH_THREAD_NAME.to_string())
            .spawn(move || {
                let result = guarded(REFRESH_THREAD_NAME, compute).and_then(Result::ok);
                cache.end_refresh(&thread_key, generation, result);
            })
            .is_ok()
    }

    fn flight(&self, key: &K) -> Arc<Mutex<()>> {
        Arc::clone(
            lock(&self.shared.flights)
                .entry(key.clone())
                .or_insert_with(|| Arc::new(Mutex::new(()))),
        )
    }

    fn cached(&self, key: &K) -> Option<V> {
        lock(&self.shared.entries)
            .get(key)
            .map(|entry| entry.value.clone())
    }

    /// The cached value, whatever its age (a stale one starts a background refresh through
    /// `compute`). Only a key never computed waits for `compute`; its error is returned, not cached.
    pub fn get<E>(
        &self,
        key: K,
        compute: impl FnOnce() -> Result<V, E> + Send + 'static,
    ) -> Result<V, E> {
        match self.lookup(&key) {
            Lookup::Fresh(value) | Lookup::Stale(value) => Ok(value),
            Lookup::Refresh(value) => {
                if !self.spawn_refresh(key.clone(), compute) {
                    self.end_refresh(&key, self.generation(), None);
                }
                Ok(value)
            }
            Lookup::Missing => {
                let flight = self.flight(&key);
                let _turn = lock(&flight);
                if let Some(value) = self.cached(&key) {
                    return Ok(value);
                }
                let generation = self.generation();
                let computed = compute();
                if let Ok(value) = &computed {
                    self.store_if_current(key.clone(), value.clone(), generation, Instant::now());
                }
                lock(&self.shared.flights).remove(&key);
                computed
            }
        }
    }

    /// Computes now, stores the value and returns it, whatever is cached.
    pub fn refresh<E>(&self, key: K, compute: impl FnOnce() -> Result<V, E>) -> Result<V, E> {
        let generation = self.generation();
        let value = compute()?;
        self.store_if_current(key, value.clone(), generation, Instant::now());
        Ok(value)
    }

    /// Stores `value` as if it had been computed at `stored_at`.
    pub fn store_at(&self, key: K, value: V, stored_at: Instant) {
        self.store_if_current(key, value, self.generation(), stored_at);
    }

    fn read_since(&self, key: &K, newer_than: Option<Instant>) -> Option<V> {
        lock(&self.shared.entries)
            .get(key)
            .filter(|entry| {
                newer_than.map_or(entry.stored_at.elapsed() < self.ttl(), |asked| {
                    entry.stored_at > asked
                })
            })
            .map(|entry| entry.value.clone())
    }

    /// The value computed after `newer_than`, or within the TTL without one; else `compute` gets
    /// the held value and concurrent callers share its result, dated from when it began.
    pub fn get_since(
        &self,
        key: K,
        newer_than: Option<Instant>,
        compute: impl FnOnce(Option<V>) -> V,
    ) -> V {
        if let Some(value) = self.read_since(&key, newer_than) {
            return value;
        }
        let flight = self.flight(&key);
        let _turn = lock(&flight);
        if let Some(value) = self.read_since(&key, newer_than) {
            return value;
        }
        let (started, generation) = (Instant::now(), self.generation());
        let value = compute(self.cached(&key));
        self.store_if_current(key, value.clone(), generation, started);
        value
    }

    /// An expired value younger than `limit` at once, `compute` running behind it; anything
    /// else as [`Self::get_since`].
    pub fn get_within(
        &self,
        key: K,
        limit: Duration,
        compute: impl FnOnce(Option<V>) -> V + Send + 'static,
    ) -> V {
        let expired = self.ttl()..limit;
        let stale = lock(&self.shared.entries)
            .get(&key)
            .filter(|entry| expired.contains(&entry.stored_at.elapsed()))
            .map(|entry| entry.value.clone());
        let Some(value) = stale else {
            return self.get_since(key, None, compute);
        };
        if try_lock(&self.flight(&key)).is_some() {
            let cache = self.clone();
            let _ = std::thread::Builder::new()
                .name(REFRESH_THREAD_NAME.to_string())
                .spawn(move || {
                    guarded(REFRESH_THREAD_NAME, move || {
                        cache.get_since(key, None, compute)
                    });
                });
        }
        value
    }

    /// Forgets every entry; a refresh running meanwhile does not bring one back.
    pub fn clear(&self) {
        self.shared.generation.fetch_add(1, Ordering::SeqCst);
        lock(&self.shared.entries).clear();
    }
}

#[cfg(test)]
#[path = "../tests/unit/swr_cache_tests.rs"]
mod tests;
