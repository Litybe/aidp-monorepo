use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

use serde_json::Value;

use super::{parse_acp_config_options, CatalogCache};
use crate::models::AcpCatalog;

const FIXTURE: &str = include_str!("../fixtures/hermes_catalog/config_options.json");
const PROGRAM: &str = "hermes";
const OTHER_PROGRAM: &str = "other";
const LONG_TTL: Duration = Duration::from_secs(60);
const WAIT: Duration = Duration::from_secs(5);
const SETTLE: Duration = Duration::from_millis(100);

fn fixture() -> Value {
    serde_json::from_str(FIXTURE).unwrap()
}

#[test]
fn config_options_give_models_and_efforts() {
    let catalog = parse_acp_config_options(&fixture()).unwrap();
    let ids: Vec<&str> = catalog.models.iter().map(|(id, _)| id.as_str()).collect();
    assert_eq!(
        ids,
        [
            "custom:freellm:auto",
            "anthropic:claude-opus",
            "nous:hermes-4"
        ]
    );
    assert_eq!(catalog.models[0].1, "auto (freellm)");
    assert_eq!(catalog.models[1].1, "anthropic:claude-opus");
    assert_eq!(catalog.efforts, ["none", "low", "medium", "high"]);
    assert_eq!(catalog.default_effort.as_deref(), Some("medium"));
}

#[test]
fn config_options_without_models_give_nothing() {
    assert!(parse_acp_config_options(&Value::Null).is_none());
    assert!(
        parse_acp_config_options(&serde_json::json!([{"id": "model", "options": []}])).is_none()
    );
}

fn leaked_cache() -> &'static CatalogCache {
    Box::leak(Box::new(CatalogCache::new()))
}

fn named(name: &str) -> Option<AcpCatalog> {
    Some(AcpCatalog {
        models: vec![(name.to_string(), name.to_string())],
        ..AcpCatalog::default()
    })
}

/// Asks until the catalog lists `name`; the probe it may start answers `name`.
fn wait_for(
    cache: &'static CatalogCache,
    program: &str,
    env: &[(String, String)],
    ttl: Duration,
    name: &'static str,
) {
    let deadline = Instant::now() + WAIT;
    while cache
        .get_or_start(Path::new(program), env, ttl, move || named(name))
        .is_none_or(|catalog| catalog.models[0].0 != name)
    {
        assert!(Instant::now() < deadline, "{name} never listed");
        std::thread::yield_now();
    }
}

#[test]
fn a_probe_never_blocks_the_caller_and_runs_once() {
    let cache = leaked_cache();
    let (release, blocked) = mpsc::channel::<()>();
    let program = Path::new(PROGRAM);
    let first = cache.get_or_start(program, &[], LONG_TTL, move || {
        blocked.recv().ok()?;
        named("slow")
    });
    assert!(first.is_none());
    assert!(cache
        .get_or_start(program, &[], LONG_TTL, || named("second"))
        .is_none());
    release.send(()).unwrap();
    wait_for(cache, PROGRAM, &[], LONG_TTL, "slow");
}

#[test]
fn a_failed_probe_is_remembered_for_the_ttl() {
    let cache = leaked_cache();
    let program = Path::new(PROGRAM);
    let (done, finished) = mpsc::channel();
    let first = cache.get_or_start(program, &[], LONG_TTL, move || {
        done.send(()).unwrap();
        None
    });
    assert!(first.is_none());
    finished.recv_timeout(WAIT).unwrap();
    let again = Arc::new(AtomicUsize::new(0));
    let deadline = Instant::now() + SETTLE;
    while Instant::now() < deadline {
        let runs = again.clone();
        let catalog = cache.get_or_start(program, &[], LONG_TTL, move || {
            runs.fetch_add(1, Ordering::SeqCst);
            None
        });
        assert!(catalog.is_none());
        std::thread::yield_now();
    }
    assert_eq!(again.load(Ordering::SeqCst), 0);
}

#[test]
fn each_program_and_environment_has_its_own_catalog() {
    let cache = leaked_cache();
    let home = [("HERMES_HOME".to_string(), "other".to_string())];
    wait_for(cache, PROGRAM, &[], LONG_TTL, "plain");
    wait_for(cache, PROGRAM, &home, LONG_TTL, "homed");
    wait_for(cache, OTHER_PROGRAM, &[], LONG_TTL, "other");
    wait_for(cache, PROGRAM, &[], LONG_TTL, "plain");
}

#[test]
fn a_stale_catalog_is_served_while_the_next_one_is_read() {
    let cache = leaked_cache();
    wait_for(cache, PROGRAM, &[], LONG_TTL, "old");
    let stale = cache.get_or_start(Path::new(PROGRAM), &[], Duration::ZERO, || named("new"));
    assert_eq!(stale.map(|c| c.models[0].0.clone()).as_deref(), Some("old"));
    wait_for(cache, PROGRAM, &[], LONG_TTL, "new");
}

#[test]
fn a_refresh_replaces_a_fresh_catalog_and_a_failed_one_keeps_it() {
    let cache = leaked_cache();
    let program = Path::new(PROGRAM);
    assert!(cache.refresh(program, &[], || named("old")));
    assert!(cache.refresh(program, &[], || named("new")));
    assert!(!cache.refresh(program, &[], || None));
    wait_for(cache, PROGRAM, &[], LONG_TTL, "new");
}
