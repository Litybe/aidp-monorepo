use std::collections::BTreeMap;

use super::*;

const BUILT_IN_MODEL: &str = "built-in-model";
const MAPPED_MODEL: &str = "mapped-model";
const CATALOG_MODEL: &str = "catalog-model";
const LOW: &str = "low";
const HIGH: &str = "high";
const TIER: &str = "medium";

fn entry_mapping(model: &str) -> ProviderEntry {
    ProviderEntry {
        models: BTreeMap::from([(TIER.to_string(), model.to_string())]),
        ..ProviderEntry::default()
    }
}

#[test]
fn the_built_in_list_leads_and_mapped_models_follow_once() {
    let catalog = entry_catalog(
        &entry_mapping(MAPPED_MODEL),
        vec![ModelChoice::new(BUILT_IN_MODEL, &[LOW])],
        |model| ModelChoice::new(model, &[]),
    );
    let ids: Vec<&str> = catalog.iter().map(|choice| choice.id.as_str()).collect();
    assert_eq!(ids, [BUILT_IN_MODEL, MAPPED_MODEL]);
}

#[test]
fn a_mapped_model_already_built_in_adds_its_efforts() {
    let catalog = entry_catalog(
        &entry_mapping(BUILT_IN_MODEL),
        vec![ModelChoice::new(BUILT_IN_MODEL, &[LOW])],
        |model| ModelChoice::new(model, &[HIGH]),
    );
    assert_eq!(catalog, [ModelChoice::new(BUILT_IN_MODEL, &[LOW, HIGH])]);
}

#[test]
fn the_entry_catalog_replaces_everything_else() {
    let mut entry = entry_mapping(MAPPED_MODEL);
    entry.catalog = vec![ModelChoice::new(CATALOG_MODEL, &[])];
    let catalog = entry_catalog(
        &entry,
        vec![ModelChoice::new(BUILT_IN_MODEL, &[LOW])],
        |model| ModelChoice::new(model, &[]),
    );
    assert_eq!(catalog, entry.catalog);
}

#[test]
fn only_an_effort_the_model_lists_is_passed() {
    let catalog = [ModelChoice::new(BUILT_IN_MODEL, &[LOW])];
    assert_eq!(
        accepted_effort(&catalog, Some(BUILT_IN_MODEL), Some(LOW)),
        Some(LOW)
    );
    assert_eq!(
        accepted_effort(&catalog, Some(BUILT_IN_MODEL), Some(HIGH)),
        None
    );
    assert_eq!(
        accepted_effort(&catalog, Some(MAPPED_MODEL), Some(LOW)),
        None
    );
    assert_eq!(accepted_effort(&catalog, None, Some(LOW)), None);
    assert_eq!(accepted_effort(&catalog, Some(BUILT_IN_MODEL), None), None);
}
