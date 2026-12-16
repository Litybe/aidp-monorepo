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
fn unit_tests_never_spawn_hermes() {
    assert!(acp_catalog(Path::new(PROGRAM), &[]).is_none());
}

#[test]
#[ignore = "runs the real `hermes acp`"]
fn live_probe() {
    let program = crate::hermes_program::hermes_program("hermes", false).unwrap();
    let started = std::time::Instant::now();
    let catalog = super::probe_acp(&program, &[], Duration::from_secs(60)).expect("catalog");
    let mut per_provider = std::collections::BTreeMap::<String, usize>::new();
    for (value, _) in &catalog.models {
        let provider = value
            .rsplit_once(':')
            .map_or(value.as_str(), |(head, _)| head);
        *per_provider.entry(provider.to_string()).or_default() += 1;
    }
    println!("program={}", program.display());
    println!(
        "latency={:?} models={}",
        started.elapsed(),
        catalog.models.len()
    );
    println!("providers={per_provider:?}");
    println!(
        "efforts={:?} default={:?}",
        catalog.efforts, catalog.default_effort
    );
    assert!(!catalog.models.is_empty());
}
