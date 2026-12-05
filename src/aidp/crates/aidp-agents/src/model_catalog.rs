//! The models a provider offers: its entry's own catalog, else its built-in list and the models its entry maps.

use crate::models::model_choice::ModelChoice;
use crate::models::provider_entry::ProviderEntry;

/// `base` followed by each choice of `extra` whose id is not already listed; a repeated id adds its efforts.
pub fn merge_choices(base: Vec<ModelChoice>, extra: Vec<ModelChoice>) -> Vec<ModelChoice> {
    let mut merged = base;
    for choice in extra {
        match merged.iter_mut().find(|known| known.id == choice.id) {
            Some(known) => {
                for effort in choice.efforts {
                    if !known.accepts(&effort) {
                        known.efforts.push(effort);
                    }
                }
            }
            None => merged.push(choice),
        }
    }
    merged
}

/// The catalog of `entry`: its `catalog` when set, else `built_in` then the models its tiers map,
/// each turned into a choice by `choice_of`.
pub fn entry_catalog(
    entry: &ProviderEntry,
    built_in: Vec<ModelChoice>,
    choice_of: impl Fn(&str) -> ModelChoice,
) -> Vec<ModelChoice> {
    if !entry.catalog.is_empty() {
        return entry.catalog.clone();
    }
    let mapped = entry
        .models
        .values()
        .filter(|model| !model.trim().is_empty())
        .map(|model| choice_of(model))
        .collect();
    merge_choices(built_in, mapped)
}

/// The effort to pass for `model`: `effort` when the catalog lists the model and the model accepts
/// it, else none (an unknown pair is ignored, never refused, so routed launches keep working).
pub fn accepted_effort<'a>(
    catalog: &[ModelChoice],
    model: Option<&str>,
    effort: Option<&'a str>,
) -> Option<&'a str> {
    let effort = effort.filter(|effort| !effort.trim().is_empty())?;
    let model = model?;
    catalog
        .iter()
        .any(|choice| choice.id == model && choice.accepts(effort))
        .then_some(effort)
}

#[cfg(test)]
#[path = "../tests/unit/model_catalog_tests.rs"]
mod tests;
