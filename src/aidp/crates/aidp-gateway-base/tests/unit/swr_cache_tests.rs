use super::*;
use std::sync::atomic::AtomicUsize;
use std::time::Instant;

const KEY: &str = "key";
const SECOND_KEY: &str = "second";
const DOWN: &str = "down";
const LONG_TTL: Duration = Duration::from_secs(600);
const WAIT_LIMIT: Duration = Duration::from_secs(5);
const POLL: Duration = Duration::from_millis(5);
const SLOW_COMPUTE: Duration = Duration::from_millis(500);
const FAST_ANSWER: Duration = Duration::from_millis(300);

fn wait_until(condition: impl Fn() -> bool) {
    let deadline = Instant::now() + WAIT_LIMIT;
    while !condition() && Instant::now() < deadline {
        std::thread::sleep(POLL);
    }
}

fn counted(
    calls: &Arc<AtomicUsize>,
    value: u32,
) -> impl FnOnce() -> Result<u32, String> + Send + 'static {
    let calls = Arc::clone(calls);
    move || {
        calls.fetch_add(1, Ordering::SeqCst);
        Ok(value)
    }
}

fn value_of(cache: &SwrCache<&'static str, u32>, key: &'static str) -> Option<u32> {
    cache.cached(&key)
}

#[test]
fn a_fresh_value_is_served_without_computing_again() {
    let cache = SwrCache::new(LONG_TTL);
    let calls = Arc::new(AtomicUsize::new(0));
    assert_eq!(cache.get(KEY, counted(&calls, 1)), Ok(1));
    assert_eq!(cache.get(KEY, counted(&calls, 2)), Ok(1));
    assert_eq!(calls.load(Ordering::SeqCst), 1);
}

#[test]
fn a_stale_value_is_served_at_once_then_replaced_in_the_background() {
    let cache = SwrCache::new(Duration::ZERO);
    let calls = Arc::new(AtomicUsize::new(0));
    assert_eq!(cache.get(KEY, counted(&calls, 1)), Ok(1));
    assert_eq!(cache.get(KEY, counted(&calls, 2)), Ok(1));
    wait_until(|| value_of(&cache, KEY) == Some(2));
    assert_eq!(value_of(&cache, KEY), Some(2));
    assert_eq!(calls.load(Ordering::SeqCst), 2);
}

#[test]
fn a_stale_read_never_waits_for_the_refresh() {
    let cache = SwrCache::new(Duration::ZERO);
    cache.get(KEY, || Ok::<_, String>(1)).unwrap();
    let started = Instant::now();
    let served = cache.get(KEY, || {
        std::thread::sleep(SLOW_COMPUTE);
        Ok::<_, String>(2)
    });
    assert_eq!(served, Ok(1));
    assert!(started.elapsed() < FAST_ANSWER);
}

#[test]
fn a_failed_refresh_keeps_the_last_value() {
    let cache = SwrCache::new(Duration::ZERO);
    cache.get(KEY, || Ok::<_, String>(1)).unwrap();
    assert_eq!(cache.get(KEY, || Err(DOWN.to_string())), Ok(1));
    wait_until(|| !lock(&cache.shared.entries)[KEY].refreshing);
    assert_eq!(value_of(&cache, KEY), Some(1));
}

#[test]
fn the_first_read_of_a_key_returns_its_error_and_caches_nothing() {
    let cache: SwrCache<&'static str, u32> = SwrCache::new(LONG_TTL);
    assert_eq!(
        cache.get(KEY, || Err(DOWN.to_string())),
        Err(DOWN.to_string())
    );
    assert_eq!(value_of(&cache, KEY), None);
}

#[test]
fn keys_are_cached_apart() {
    let cache = SwrCache::new(LONG_TTL);
    assert_eq!(cache.get(KEY, || Ok::<_, String>(1)), Ok(1));
    assert_eq!(cache.get(SECOND_KEY, || Ok::<_, String>(2)), Ok(2));
    assert_eq!(cache.get(KEY, || Ok::<_, String>(9)), Ok(1));
}

#[test]
fn refresh_computes_now_and_stores() {
    let cache = SwrCache::new(LONG_TTL);
    cache.get(KEY, || Ok::<_, String>(1)).unwrap();
    assert_eq!(cache.refresh(KEY, || Ok::<_, String>(5)), Ok(5));
    assert_eq!(cache.get(KEY, || Ok::<_, String>(9)), Ok(5));
}

#[test]
fn clear_forgets_values_and_drops_a_refresh_running_meanwhile() {
    let cache = SwrCache::new(Duration::ZERO);
    cache.get(KEY, || Ok::<_, String>(1)).unwrap();
    cache
        .get(KEY, || {
            std::thread::sleep(Duration::from_millis(200));
            Ok::<_, String>(2)
        })
        .unwrap();
    cache.clear();
    std::thread::sleep(Duration::from_millis(400));
    assert_eq!(value_of(&cache, KEY), None);
}

#[test]
fn concurrent_first_reads_of_a_key_compute_once() {
    let cache = SwrCache::new(LONG_TTL);
    let calls = Arc::new(AtomicUsize::new(0));
    std::thread::scope(|scope| {
        for _ in 0..4 {
            let (cache, calls) = (cache.clone(), Arc::clone(&calls));
            scope.spawn(move || {
                cache
                    .get(KEY, move || {
                        std::thread::sleep(Duration::from_millis(100));
                        calls.fetch_add(1, Ordering::SeqCst);
                        Ok::<_, String>(1)
                    })
                    .unwrap();
            });
        }
    });
    assert_eq!(calls.load(Ordering::SeqCst), 1);
}

const EVICT_AFTER: Duration = Duration::from_millis(40);
const SMALL_SWEEP: usize = 3;
const SMALL_CAP: usize = 6;

fn small_cache() -> SwrCache<u32, u32> {
    SwrCache::with_limits(
        LONG_TTL,
        EvictionLimits {
            evict_after: EVICT_AFTER,
            sweep_above: SMALL_SWEEP,
            max_entries: SMALL_CAP,
        },
    )
}

#[test]
fn entries_nobody_refreshed_for_a_while_are_dropped_when_new_ones_arrive() {
    let cache = small_cache();
    for key in 0..4 {
        cache.get(key, move || Ok::<_, String>(key)).unwrap();
    }
    std::thread::sleep(EVICT_AFTER * 2);
    cache.get(100, move || Ok::<_, String>(100)).unwrap();
    assert_eq!(cache.len(), 1);
    assert_eq!(cache.get(100, move || Err::<u32, _>("recomputed")), Ok(100));
}

#[test]
fn a_flood_of_distinct_keys_never_exceeds_the_cap() {
    let cache = small_cache();
    for key in 0..500 {
        cache.get(key, move || Ok::<_, String>(key)).unwrap();
        assert!(cache.len() <= SMALL_CAP);
    }
    assert_eq!(cache.len(), SMALL_CAP);
    assert_eq!(cache.get(499, move || Err::<u32, _>("recomputed")), Ok(499));
}

#[test]
fn a_computed_key_leaves_no_in_flight_marker_behind() {
    let cache = small_cache();
    for key in 0..50 {
        cache.get(key, move || Ok::<_, String>(key)).unwrap();
    }
    assert!(lock(&cache.shared.flights).is_empty());
}

#[test]
fn a_live_cache_reads_its_ttl_from_the_settings() {
    let mut settings = aidp_core::models::system_settings::SystemSettings::default();
    settings.caches.worktrees_ttl_seconds = 600;
    aidp_core::settings::install(settings);
    let cache: SwrCache<&'static str, u32> =
        SwrCache::live(|| aidp_core::settings::current().caches.worktrees_ttl());
    assert_eq!(cache.ttl(), Duration::from_secs(600));
}

#[test]
fn a_deadline_after_the_maximum_duration_does_not_panic() {
    let before = Instant::now();
    assert!(deadline_after(Duration::MAX) >= before);
    assert!(deadline_after(Duration::from_secs(1)) > before);
}

#[test]
fn a_value_computed_across_a_clear_is_returned_but_not_stored() {
    let cache: SwrCache<&str, u32> = SwrCache::new(LONG_TTL);
    let other = cache.clone();
    let first = cache.get(KEY, move || {
        other.clear();
        Ok::<_, ()>(1)
    });
    assert_eq!(first, Ok(1));
    assert_eq!(cache.len(), 0);
    let other = cache.clone();
    let forced = cache.refresh(KEY, || {
        other.clear();
        Ok::<_, ()>(2)
    });
    assert_eq!(forced, Ok(2));
    assert_eq!(cache.len(), 0);
}

#[test]
fn a_panicking_refresh_leaves_the_key_refreshable() {
    let cache: SwrCache<&str, u32> = SwrCache::new(Duration::ZERO);
    assert_eq!(cache.get(KEY, || Ok::<_, ()>(1)), Ok(1));
    assert_eq!(
        cache.get(KEY, || -> Result<u32, ()> { panic!("refresh failed") }),
        Ok(1)
    );
    let deadline = Instant::now() + WAIT_LIMIT;
    let mut value = Ok(1);
    while value == Ok(1) && Instant::now() < deadline {
        std::thread::sleep(POLL);
        value = cache.get(KEY, || Ok::<_, ()>(2));
    }
    assert_eq!(value, Ok(2));
}

#[test]
fn a_read_newer_than_an_instant_recomputes_from_the_held_value() {
    let cache: SwrCache<&str, u32> = SwrCache::new(LONG_TTL);
    assert_eq!(cache.get_since(KEY, None, |_| 1), 1);
    assert_eq!(cache.get_since(KEY, None, |_| 2), 1);
    std::thread::sleep(POLL);
    let asked = Instant::now();
    std::thread::sleep(POLL);
    let next = cache.get_since(KEY, Some(asked), |held| held.map_or(0, |value| value + 10));
    assert_eq!(next, 11);
}
