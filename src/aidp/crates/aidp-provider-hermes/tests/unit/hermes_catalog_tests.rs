use std::cell::Cell;
use std::path::Path;
use std::time::Duration;

use serde_json::Value;

use super::{acp_catalog, parse_acp_config_options, CatalogCache};
use crate::models::AcpCatalog;

const FIXTURE: &str = include_str!("../fixtures/hermes_catalog/config_options.json");
const PROGRAM: &str = "hermes";
const OTHER_PROGRAM: &str = "other";
const LONG_TTL: Duration = Duration::from_secs(60);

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

#[test]
fn cache_probes_once_per_program_and_ttl() {
    let cache = CatalogCache::new();
    let calls = Cell::new(0);
    let probe = || {
        calls.set(calls.get() + 1);
        Some(AcpCatalog::default())
    };
    cache.get_or_probe(Path::new(PROGRAM), LONG_TTL, probe);
    cache.get_or_probe(Path::new(PROGRAM), LONG_TTL, probe);
    assert_eq!(calls.get(), 1);
    cache.get_or_probe(Path::new(OTHER_PROGRAM), LONG_TTL, probe);
    assert_eq!(calls.get(), 2);
    cache.get_or_probe(Path::new(OTHER_PROGRAM), Duration::ZERO, probe);
    assert_eq!(calls.get(), 3);
}

#[test]
fn cache_keeps_a_failed_probe() {
    let cache = CatalogCache::new();
    let calls = Cell::new(0);
    let probe = || {
        calls.set(calls.get() + 1);
        None
    };
    assert!(cache
        .get_or_probe(Path::new(PROGRAM), LONG_TTL, probe)
        .is_none());
    assert!(cache
        .get_or_probe(Path::new(PROGRAM), LONG_TTL, probe)
        .is_none());
    assert_eq!(calls.get(), 1);
}

#[test]
fn a_refresh_replaces_a_fresh_catalog_and_a_failed_one_keeps_it() {
    let cache = CatalogCache::new();
    let named = |name: &str| {
        Some(AcpCatalog {
            models: vec![(name.to_string(), name.to_string())],
            ..AcpCatalog::default()
        })
    };
    let first_model = || {
        cache
            .get_or_probe(Path::new(PROGRAM), LONG_TTL, || None)
            .map(|catalog| catalog.models[0].0.clone())
    };
    assert!(cache.refresh(Path::new(PROGRAM), || named("old")));
    assert!(cache.refresh(Path::new(PROGRAM), || named("new")));
    assert!(!cache.refresh(Path::new(PROGRAM), || None));
    assert_eq!(first_model().as_deref(), Some("new"));
}

#[test]
fn unit_tests_never_spawn_hermes() {
    assert!(acp_catalog(Path::new(PROGRAM), &[]).is_none());
}
