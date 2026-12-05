use std::collections::BTreeMap;

use super::*;

const LISTING: &str = include_str!("../fixtures/gemini/list_models.txt");
const LISTED_ONLY: &str = "gemini-9-pro";
const MAPPED: &str = "pro";

#[test]
fn a_real_listing_gives_its_model_ids() {
    assert_eq!(
        parse_model_list(LISTING),
        [
            "auto",
            "gemini-2.5-pro",
            "gemini-3.5-flash",
            "gemini-3.1-flash-lite"
        ]
    );
}

#[test]
fn the_catalog_adds_listed_and_mapped_models_once_and_no_effort() {
    let entry = ProviderEntry {
        models: BTreeMap::from([("high".to_string(), MAPPED.to_string())]),
        ..ProviderEntry::default()
    };
    let listed = [BUILT_IN_MODELS[0].to_string(), LISTED_ONLY.to_string()];
    let catalog = gemini_catalog(&entry, &listed);
    let ids: Vec<&str> = catalog.iter().map(|choice| choice.id.as_str()).collect();
    let mut expected: Vec<&str> = BUILT_IN_MODELS.to_vec();
    expected.extend([LISTED_ONLY, MAPPED]);
    assert_eq!(ids, expected);
    assert!(catalog.iter().all(|choice| choice.efforts.is_empty()));
}
