use std::collections::BTreeMap;

use super::*;

const HYDROGEN: &str = "gemini-4-hydrogen";
const HYDROGEN_HIGH: &str = "gemini-4-hydrogen-high";
const SONNET: &str = "claude-sonnet-5-5";
const SONNET_MEDIUM: &str = "claude-sonnet-5-5-medium";
const NO_EFFORT_SLUG: &str = "gemini-4-flash";
const HIGH: &str = "high";
const MEDIUM: &str = "medium";
const UNKNOWN_EFFORT: &str = "xhigh";

#[test]
fn a_slug_splits_on_a_known_effort_only() {
    assert_eq!(split_slug(HYDROGEN_HIGH), (HYDROGEN, Some(HIGH)));
    assert_eq!(split_slug(SONNET_MEDIUM), (SONNET, Some(MEDIUM)));
    assert_eq!(split_slug(NO_EFFORT_SLUG), (NO_EFFORT_SLUG, None));
    assert_eq!(split_slug(SONNET), (SONNET, None));
}

#[test]
fn the_catalog_lists_built_in_models_then_the_entry_slugs_split() {
    let entry = ProviderEntry {
        models: BTreeMap::from([
            ("low".to_string(), SONNET_MEDIUM.to_string()),
            ("high".to_string(), HYDROGEN_HIGH.to_string()),
        ]),
        ..ProviderEntry::default()
    };
    let catalog = antigravity_catalog(&entry);
    let ids: Vec<&str> = catalog.iter().map(|choice| choice.id.as_str()).collect();
    assert_eq!(ids, [HYDROGEN, "gemini-4-neon", "gemini-4-carbon", SONNET]);
    assert_eq!(catalog[0].efforts, ["low", MEDIUM, HIGH]);
    assert_eq!(catalog[0].default_effort.as_deref(), Some(MEDIUM));
    assert_eq!(catalog[3].efforts, [MEDIUM]);
}

#[test]
fn a_launch_joins_the_model_and_its_effort_back() {
    let catalog = antigravity_catalog(&ProviderEntry::default());
    assert_eq!(
        launch_slug(&catalog, Some(HYDROGEN), Some(HIGH)).as_deref(),
        Some(HYDROGEN_HIGH)
    );
    assert_eq!(
        launch_slug(&catalog, Some(HYDROGEN), Some(UNKNOWN_EFFORT)).as_deref(),
        Some(HYDROGEN)
    );
    assert_eq!(
        launch_slug(&catalog, Some(HYDROGEN_HIGH), Some(MEDIUM)).as_deref(),
        Some(HYDROGEN_HIGH)
    );
    assert_eq!(
        launch_slug(&catalog, Some(NO_EFFORT_SLUG), Some(HIGH)).as_deref(),
        Some(NO_EFFORT_SLUG)
    );
    assert_eq!(launch_slug(&catalog, None, Some(HIGH)), None);
}
