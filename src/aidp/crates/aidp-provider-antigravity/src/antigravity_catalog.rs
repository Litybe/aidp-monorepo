//! The models `agy` offers: a slug split into a model and its effort for the catalog, joined back at launch.

use aidp_core::models::enums::EffortLevel;
use std::path::Path;

use aidp_agents::ProviderEntry;
use aidp_api_types::ModelChoice;
use aidp_provider_stdio::models::constants::child_process::LIST_MODELS_TIMEOUT;
use aidp_provider_stdio::streams::run_listing;

use crate::models::constants::antigravity_catalog::{
    AGY_EFFORTS, BUILT_IN_EFFORTS, BUILT_IN_MODELS, EFFORT_SEPARATOR, LABEL_EFFORT_CLOSE,
    LABEL_EFFORT_OPEN, LIST_MODELS_ARG, SLUG_LABEL_SEPARATOR,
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

fn default_effort(efforts: &[String]) -> Option<String> {
    efforts
        .iter()
        .find(|effort| effort.as_str() == EffortLevel::Medium.as_str())
        .or(efforts.first())
        .cloned()
}

fn choice(model: &str, efforts: &[&str]) -> ModelChoice {
    let mut choice = ModelChoice::new(model, efforts);
    choice.default_effort = default_effort(&choice.efforts);
    choice
}

fn label_without_effort(label: &str, effort: Option<&str>) -> String {
    let trimmed = label.trim();
    if let Some(effort) = effort {
        if let Some((prefix, suffix)) = trimmed.rsplit_once(LABEL_EFFORT_OPEN) {
            if let Some(inner) = suffix.strip_suffix(LABEL_EFFORT_CLOSE) {
                if inner.eq_ignore_ascii_case(effort) {
                    return prefix.trim().to_string();
                }
            }
        }
    }
    trimmed.to_string()
}

/// The models of an `agy models` listing: each `slug\tlabel` line grouped by base model.
pub fn parse_model_list(text: &str) -> Vec<ModelChoice> {
    let mut choices: Vec<ModelChoice> = Vec::new();
    for line in text.lines() {
        let Some((raw_slug, raw_label)) = line.split_once(SLUG_LABEL_SEPARATOR) else {
            continue;
        };
        let slug = raw_slug.trim();
        if slug.is_empty() || slug.contains(char::is_whitespace) {
            continue;
        }
        let (model, effort) = split_slug(slug);
        let label = label_without_effort(raw_label, effort);
        let label = if label.is_empty() {
            model.to_string()
        } else {
            label
        };
        if let Some(existing) = choices.iter_mut().find(|item| item.id == model) {
            if let Some(effort) = effort {
                if !existing.accepts(effort) {
                    existing.efforts.push(effort.to_string());
                    existing.default_effort = default_effort(&existing.efforts);
                }
            }
            if existing.label.is_empty() {
                existing.label = label;
            }
        } else {
            let mut item = match effort {
                Some(effort) => choice(model, &[effort]),
                None => choice(model, &[]),
            };
            item.label = label;
            choices.push(item);
        }
    }
    choices
}

/// Runs `program models` with `env`; none when it fails or outlasts its timeout (it is then killed).
pub fn list_models(program: &Path, env: &[(String, String)]) -> Option<Vec<ModelChoice>> {
    let text = run_listing(program, &[LIST_MODELS_ARG], env, LIST_MODELS_TIMEOUT)?;
    Some(parse_model_list(&text)).filter(|models| !models.is_empty())
}

/// The models `agy models` listed, or the built-in models until then, plus each slug the entry maps, split.
pub fn antigravity_catalog(entry: &ProviderEntry, listed: &[ModelChoice]) -> Vec<ModelChoice> {
    let base = if listed.is_empty() {
        BUILT_IN_MODELS
            .iter()
            .map(|model| choice(model, &BUILT_IN_EFFORTS))
            .collect()
    } else {
        listed.to_vec()
    };
    aidp_agents::model_catalog::entry_catalog(entry, base, |slug| match split_slug(slug) {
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
        match aidp_agents::model_catalog::accepted_effort(catalog, Some(model), effort) {
            Some(effort) => format!("{model}{EFFORT_SEPARATOR}{effort}"),
            None => model.to_string(),
        },
    )
}

#[cfg(test)]
#[path = "../tests/unit/antigravity_catalog_tests.rs"]
mod tests;
