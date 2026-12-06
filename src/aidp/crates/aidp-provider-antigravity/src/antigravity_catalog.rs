//! The models `agy` offers: a slug split into a model and its effort for the catalog, joined back at launch.

use aidp_agents::{ModelChoice, ProviderEntry};

use crate::models::constants::antigravity_catalog::{
    AGY_EFFORTS, BUILT_IN_MODELS, DEFAULT_EFFORT, EFFORT_SEPARATOR,
};

/// `slug` as (model, effort) when it ends with a known effort, else (slug, none).
pub fn split_slug(slug: &str) -> (&str, Option<&str>) {
    match slug.rsplit_once(EFFORT_SEPARATOR) {
        Some((model, effort)) if !model.is_empty() && AGY_EFFORTS.contains(&effort) => {
            (model, Some(effort))
        }
        _ => (slug, None),
    }
}

fn choice(model: &str, efforts: &[&str]) -> ModelChoice {
    let mut choice = ModelChoice::new(model, efforts);
    choice.default_effort = efforts
        .iter()
        .find(|effort| **effort == DEFAULT_EFFORT)
        .or(efforts.first())
        .map(|effort| (*effort).to_string());
    choice
}

/// The built-in models with every effort, then each slug the entry maps, split.
pub fn antigravity_catalog(entry: &ProviderEntry) -> Vec<ModelChoice> {
    let built_in = BUILT_IN_MODELS
        .iter()
        .map(|model| choice(model, &AGY_EFFORTS))
        .collect();
    aidp_agents::entry_catalog(entry, built_in, |slug| match split_slug(slug) {
        (model, Some(effort)) => choice(model, &[effort]),
        (model, None) => choice(model, &[]),
    })
}

/// The slug a launch passes: a slug that already carries an effort as it is, else the model joined
/// with `effort` when the catalog lists that pair, else the model alone.
pub fn launch_slug(
    catalog: &[ModelChoice],
    model: Option<&str>,
    effort: Option<&str>,
) -> Option<String> {
    let model = model.filter(|model| !model.is_empty())?;
    if split_slug(model).1.is_some() {
        return Some(model.to_string());
    }
    Some(
        match aidp_agents::accepted_effort(catalog, Some(model), effort) {
            Some(effort) => format!("{model}{EFFORT_SEPARATOR}{effort}"),
            None => model.to_string(),
        },
    )
}

#[cfg(test)]
#[path = "../tests/unit/antigravity_catalog_tests.rs"]
mod tests;
