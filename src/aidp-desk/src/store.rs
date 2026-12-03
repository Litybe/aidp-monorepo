//! Keyed query cache (react-query replacement). `get` returns what is cached and starts a fetch when the
//! key is missing or stale; in-flight requests are deduplicated; `invalidate(prefix)` marks keys stale
//! (refetched lazily, on their next `get`). No polling: freshness comes from SSE invalidation.
use crate::api::client::{ApiError, Client};
use crate::api::jobs::{typed, Done, Jobs};
use crate::api::keys::covers;
use serde::de::DeserializeOwned;
use std::any::Any;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Data older than this is refetched on its next `get`.
const STALE_AFTER: Duration = Duration::from_secs(60);
/// Keys that change rarely and are slow to build keep their data longer (refresh button and SSE still invalidate).
fn stale_after(key: &str) -> Duration {
    if key == "claude-sessions" {
        Duration::from_secs(300)
    } else {
        STALE_AFTER
    }
}
/// A key fetched more recently than this is not refetched on invalidation yet (coalesces SSE bursts).
const MIN_REFETCH_INTERVAL: Duration = Duration::from_secs(2);
/// An entry nobody read for this long is dropped.
const UNUSED_TTL: Duration = Duration::from_secs(120);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Loading,
    Ok,
    Error,
}

/// What a page sees. `data` may be present while `state` is `Error` (a failed refresh keeps the old value).
#[derive(Clone, Debug)]
pub struct Query<T> {
    pub data: Option<Arc<T>>,
    pub state: State,
    pub error: Option<ApiError>,
    /// A request is in flight (first load or refresh).
    pub fetching: bool,
}

struct Entry {
    value: Option<Arc<dyn Any + Send + Sync>>,
    error: Option<ApiError>,
    in_flight: bool,
    stale: bool,
    fetched: Option<Instant>,
    seen: Instant,
    /// Cleared when the entry is dropped, so a still-queued fetch is skipped.
    wanted: Arc<AtomicBool>,
}

pub struct Store {
    jobs: Rc<Jobs>,
    entries: HashMap<String, Entry>,
}

impl Store {
    pub fn new(jobs: Rc<Jobs>) -> Self {
        Store {
            jobs,
            entries: HashMap::new(),
        }
    }

    /// Some request is in flight.
    pub fn busy(&self) -> bool {
        self.entries.values().any(|e| e.in_flight)
    }

    /// Cached `GET /api<path>` under `key`; fetches when missing / stale.
    pub fn get<T: DeserializeOwned + Send + Sync + 'static>(
        &mut self,
        key: &str,
        path: &str,
    ) -> Query<T> {
        if self.touch(key) {
            let path = path.to_string();
            self.spawn(key, move |c| c.get::<T>(&path));
        }
        self.read(key)
    }

    /// What is cached under `key`, without starting a fetch or marking it read.
    pub fn peek<T: Send + Sync + 'static>(&self, key: &str) -> Query<T> {
        if self.entries.contains_key(key) {
            self.read(key)
        } else {
            Query {
                data: None,
                state: State::Loading,
                error: None,
                fetching: false,
            }
        }
    }

    /// Same with a custom fetch (POST-style reads, text, several calls).
    pub fn get_with<T: Send + Sync + 'static>(
        &mut self,
        key: &str,
        fetch: impl FnOnce(&Client) -> Result<T, ApiError> + Send + 'static,
    ) -> Query<T> {
        if self.touch(key) {
            self.spawn(key, fetch);
        }
        self.read(key)
    }

    /// Marks `seen`; true when a fetch must start.
    fn touch(&mut self, key: &str) -> bool {
        let e = self
            .entries
            .entry(key.to_string())
            .or_insert_with(|| Entry {
                value: None,
                error: None,
                in_flight: false,
                stale: false,
                fetched: None,
                seen: Instant::now(),
                wanted: Arc::new(AtomicBool::new(true)),
            });
        e.seen = Instant::now();
        if e.in_flight {
            return false;
        }
        if (e.value.is_none() && e.error.is_none())
            || e.fetched.is_some_and(|t| t.elapsed() > stale_after(key))
        {
            return true;
        }
        if !e.stale {
            return false;
        }
        match e.fetched.map(|t| t.elapsed()) {
            Some(age) if age < MIN_REFETCH_INTERVAL => {
                self.jobs.repaint_after(MIN_REFETCH_INTERVAL - age);
                false
            }
            _ => true,
        }
    }

    fn spawn<T: Send + Sync + 'static>(
        &mut self,
        key: &str,
        fetch: impl FnOnce(&Client) -> Result<T, ApiError> + Send + 'static,
    ) {
        let e = self.entries.get_mut(key).expect("touched");
        e.in_flight = true;
        e.stale = false;
        let wanted = e.wanted.clone();
        self.jobs.request_if(key, wanted, move |c| typed(fetch(c)));
    }

    fn read<T: Send + Sync + 'static>(&self, key: &str) -> Query<T> {
        let e = &self.entries[key];
        let data = e.value.clone().and_then(|v| v.downcast::<T>().ok());
        let state = if e.error.is_some() {
            State::Error
        } else if data.is_some() {
            State::Ok
        } else {
            State::Loading
        };
        Query {
            data,
            state,
            error: e.error.clone(),
            fetching: e.in_flight,
        }
    }

    /// A finished job (UI thread). Unknown keys (dropped meanwhile) are ignored.
    pub fn finish(&mut self, done: Done) {
        let Some(e) = self.entries.get_mut(&done.key) else {
            return;
        };
        e.in_flight = false;
        e.fetched = Some(Instant::now());
        match done.result {
            Ok(p) => {
                e.value = Some(Arc::from(p));
                e.error = None;
            }
            Err(err) => e.error = Some(err),
        }
    }

    /// Marks every key `prefix` covers stale (`""` = all). Refetched on the next `get`.
    pub fn invalidate(&mut self, prefix: &str) {
        for (k, e) in &mut self.entries {
            if covers(prefix, k) {
                e.stale = true;
            }
        }
    }

    pub fn invalidate_all(&mut self) {
        self.invalidate("");
    }

    /// Stale-marks the keys whose last fetch failed (the stream is back: try again).
    pub fn invalidate_errors(&mut self) {
        for e in self.entries.values_mut().filter(|e| e.error.is_some()) {
            e.stale = true;
        }
    }

    /// "Réessayer": refetch `key` now, even after an error.
    pub fn retry(&mut self, key: &str) {
        self.invalidate(key);
        if let Some(e) = self.entries.get_mut(key) {
            e.fetched = None;
        }
    }

    /// Drops entries nobody read lately (a still-queued fetch for them is skipped).
    pub fn gc(&mut self) {
        self.entries.retain(|_, e| {
            let keep = e.seen.elapsed() < UNUSED_TTL;
            if !keep {
                e.wanted.store(false, Ordering::Relaxed);
            }
            keep
        });
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.entries.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn store() -> (Store, Rc<Jobs>) {
        let jobs = Rc::new(Jobs::new(
            Client::new("http://127.0.0.1:1", None),
            egui::Context::default(),
        ));
        (Store::new(jobs.clone()), jobs)
    }

    fn settle(s: &mut Store, jobs: &Jobs) {
        for _ in 0..200 {
            std::thread::sleep(Duration::from_millis(5));
            let d = jobs.drain();
            if !d.is_empty() {
                d.into_iter().for_each(|x| s.finish(x));
                return;
            }
        }
        panic!("no job finished");
    }

    #[test]
    fn dedup_and_invalidate() {
        let (mut s, jobs) = store();
        let n = Arc::new(AtomicUsize::new(0));
        let fetch = |n: &Arc<AtomicUsize>| {
            let n = n.clone();
            move |_: &Client| {
                n.fetch_add(1, Ordering::SeqCst);
                Ok::<_, ApiError>(7u32)
            }
        };
        for _ in 0..5 {
            let q = s.get_with("a/x", fetch(&n));
            assert_eq!(q.state, State::Loading);
        }
        settle(&mut s, &jobs);
        assert_eq!(n.load(Ordering::SeqCst), 1);
        let q = s.get_with("a/x", fetch(&n));
        assert_eq!((q.state, q.data.map(|d| *d)), (State::Ok, Some(7)));
        s.get_with("a/x", fetch(&n));
        assert_eq!(n.load(Ordering::SeqCst), 1, "fresh: no refetch");

        s.invalidate("b");
        s.get_with("a/x", fetch(&n));
        assert_eq!(n.load(Ordering::SeqCst), 1, "other prefix untouched");
        s.invalidate("a");
        s.entries.get_mut("a/x").unwrap().fetched = Some(Instant::now() - MIN_REFETCH_INTERVAL);
        let q = s.get_with("a/x", fetch(&n));
        assert!(
            q.fetching && q.data.is_some(),
            "stale value kept while refetching"
        );
        s.get_with("a/x", fetch(&n));
        settle(&mut s, &jobs);
        assert_eq!(n.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn min_refetch_interval() {
        let (mut s, jobs) = store();
        let n = Arc::new(AtomicUsize::new(0));
        let fetch = |n: &Arc<AtomicUsize>| {
            let n = n.clone();
            move |_: &Client| {
                n.fetch_add(1, Ordering::SeqCst);
                Ok::<_, ApiError>(1u8)
            }
        };
        s.get_with("a", fetch(&n));
        settle(&mut s, &jobs);
        s.invalidate("a");
        let q = s.get_with("a", fetch(&n));
        assert!(!q.fetching, "fetched <2s ago: deferred");
        assert_eq!(n.load(Ordering::SeqCst), 1);
        s.entries.get_mut("a").unwrap().fetched =
            Some(Instant::now() - MIN_REFETCH_INTERVAL - Duration::from_millis(1));
        assert!(s.get_with("a", fetch(&n)).fetching, "due: refetched");
    }

    #[test]
    fn error_state_and_retry() {
        let (mut s, jobs) = store();
        s.get_with::<u8>("e", |_| Err(ApiError::Unreachable));
        settle(&mut s, &jobs);
        let q = s.get_with::<u8>("e", |_| Ok(1));
        assert_eq!(q.state, State::Error);
        assert!(!q.fetching, "no automatic retry loop");
        s.retry("e");
        s.get_with::<u8>("e", |_| Ok(1));
        settle(&mut s, &jobs);
        assert_eq!(s.get_with::<u8>("e", |_| Ok(2)).state, State::Ok);
    }

    #[test]
    fn gc_keeps_inflight() {
        let (mut s, _jobs) = store();
        s.get_with::<u8>("k", |_| Ok(1));
        s.gc();
        assert_eq!(s.len(), 1);
    }
}
