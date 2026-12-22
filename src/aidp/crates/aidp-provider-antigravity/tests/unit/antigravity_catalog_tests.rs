use std::collections::BTreeMap;

use super::*;

const LISTING: &str = include_str!("../fixtures/antigravity/models.txt");
const HELIUM: &str = "gemini-helium";
const HELIUM_HIGH: &str = "gemini-helium-high";
const NEON: &str = "gemini-4-neon";
const CARBON: &str = "gemini-4-carbon";
const HYDROGEN: &str = "gemini-4-hydrogen";
const ORCHESTRATOR: &str = "gemini-pro-orchestrator";
const OPUS: &str = "claude-opus-5-5";
const SONNET: &str = "claude-sonnet-5-5";
const SONNET_MEDIUM: &str = "claude-sonnet-5-5-medium";
const NO_EFFORT_SLUG: &str = "gemini-4-flash";
const LOW: &str = "low";
const MEDIUM: &str = "medium";
const HIGH: &str = "high";
const XHIGH: &str = "xhigh";
const UNKNOWN_EFFORT: &str = "ultra";

#[test]
fn a_slug_splits_on_a_known_effort_only() {
    assert_eq!(split_slug(HELIUM_HIGH), (HELIUM, Some(HIGH)));
    assert_eq!(split_slug(SONNET_MEDIUM), (SONNET, Some(MEDIUM)));
    assert_eq!(split_slug("gemini-4-neon-xhigh"), (NEON, Some(XHIGH)));
    assert_eq!(split_slug(NO_EFFORT_SLUG), (NO_EFFORT_SLUG, None));
    assert_eq!(split_slug(SONNET), (SONNET, None));
}

#[test]
fn the_catalog_lists_built_in_models_then_the_entry_slugs_split() {
    let entry = ProviderEntry {
        models: BTreeMap::from([
            (LOW.to_string(), SONNET_MEDIUM.to_string()),
            (HIGH.to_string(), HELIUM_HIGH.to_string()),
        ]),
        ..ProviderEntry::default()
    };
    let catalog = antigravity_catalog(&entry, &[]);
    let ids: Vec<&str> = catalog.iter().map(|choice| choice.id.as_str()).collect();
    assert_eq!(ids, [HELIUM, NEON, CARBON, SONNET]);
    assert_eq!(catalog[0].efforts, [LOW, MEDIUM, HIGH]);
    assert_eq!(catalog[0].default_effort.as_deref(), Some(MEDIUM));
    assert_eq!(catalog[3].efforts, [MEDIUM]);
}

#[test]
fn a_real_listing_groups_slugs_and_strips_only_effort_labels() {
    let choices = parse_model_list(LISTING);
    let ids: Vec<&str> = choices.iter().map(|item| item.id.as_str()).collect();
    assert_eq!(ids, [NEON, CARBON, HYDROGEN, ORCHESTRATOR, OPUS]);

    assert_eq!(choices[0].label, "Gemini Neon");
    assert_eq!(choices[0].efforts, [HIGH, XHIGH]);
    assert_eq!(choices[0].default_effort.as_deref(), Some(HIGH));

    assert_eq!(choices[1].label, "Gemini Carbon");
    assert_eq!(choices[1].efforts, [MEDIUM]);
    assert_eq!(choices[1].default_effort.as_deref(), Some(MEDIUM));

    assert_eq!(choices[2].label, "Gemini Hydrogen");
    assert_eq!(choices[2].efforts, [LOW]);
    assert_eq!(choices[2].default_effort.as_deref(), Some(LOW));

    assert_eq!(choices[3].label, "Orchestrator (Carbon)");
    assert!(choices[3].efforts.is_empty());
    assert_eq!(choices[3].default_effort, None);

    assert_eq!(choices[4].label, "Claude Opus 5.5");
    assert_eq!(choices[4].efforts, [LOW, HIGH]);
    assert_eq!(choices[4].default_effort.as_deref(), Some(LOW));
}

#[test]
fn a_non_empty_listing_replaces_built_in_and_keeps_entry_models() {
    let listed = parse_model_list(LISTING);
    let entry = ProviderEntry {
        models: BTreeMap::from([(LOW.to_string(), SONNET_MEDIUM.to_string())]),
        ..ProviderEntry::default()
    };
    let catalog = antigravity_catalog(&entry, &listed);
    let ids: Vec<&str> = catalog.iter().map(|item| item.id.as_str()).collect();
    assert_eq!(ids, [NEON, CARBON, HYDROGEN, ORCHESTRATOR, OPUS, SONNET]);
}

#[test]
fn a_launch_joins_the_model_and_its_effort_back() {
    let catalog = antigravity_catalog(&ProviderEntry::default(), &[]);
    assert_eq!(
        launch_slug(&catalog, Some(HELIUM), Some(HIGH)).as_deref(),
        Some(HELIUM_HIGH)
    );
    assert_eq!(
        launch_slug(&catalog, Some(HELIUM), Some(UNKNOWN_EFFORT)).as_deref(),
        Some(HELIUM)
    );
    assert_eq!(
        launch_slug(&catalog, Some(HELIUM_HIGH), Some(MEDIUM)).as_deref(),
        Some(HELIUM_HIGH)
    );
    assert_eq!(
        launch_slug(&catalog, Some(NO_EFFORT_SLUG), Some(HIGH)).as_deref(),
        Some(NO_EFFORT_SLUG)
    );
    assert_eq!(launch_slug(&catalog, None, Some(HIGH)), None);
}

#[test]
fn a_launch_uses_a_model_known_only_from_the_listing() {
    let listed = parse_model_list(LISTING);
    let catalog = antigravity_catalog(&ProviderEntry::default(), &listed);
    assert_eq!(
        launch_slug(&catalog, Some(OPUS), Some(HIGH)).as_deref(),
        Some("claude-opus-5-5-high")
    );
    assert_eq!(
        launch_slug(&catalog, Some(OPUS), Some(MEDIUM)).as_deref(),
        Some(OPUS)
    );
    assert_eq!(
        launch_slug(&catalog, Some(NEON), Some(XHIGH)).as_deref(),
        Some("gemini-4-neon-xhigh")
    );
    assert_eq!(
        launch_slug(&catalog, Some(ORCHESTRATOR), Some(HIGH)).as_deref(),
        Some(ORCHESTRATOR)
    );
}
