//! The models a Gemini entry offers: the built-in list, those `gemini --list-models` prints, then the entry's.

use std::path::Path;

use aidp_agents::ProviderEntry;
use aidp_api_types::ModelChoice;
use aidp_provider_stdio::models::constants::child_process::LIST_MODELS_TIMEOUT;
use aidp_provider_stdio::streams::run_listing;

use crate::models::constants::gemini_catalog::{
    BUILT_IN_MODELS, LABEL_CLOSE, LABEL_OPEN, LIST_MODELS_FLAG,
};

/// The model ids of a `gemini --list-models` listing: each unindented `id (label)` line.
pub fn parse_model_list(text: &str) -> Vec<String> {
    text.lines()
        .filter(|line| !line.starts_with(char::is_whitespace) && line.ends_with(LABEL_CLOSE))
        .filter_map(|line| line.split_once(LABEL_OPEN))
        .map(|(id, _)| id.trim().to_string())
        .filter(|id| !id.is_empty() && !id.contains(char::is_whitespace))
        .collect()
}

/// The built-in models, then those the CLI listed, then the entry's; none takes an effort.
pub fn gemini_catalog(entry: &ProviderEntry, listed: &[String]) -> Vec<ModelChoice> {
    let built_in = BUILT_IN_MODELS
        .iter()
        .map(|model| (*model).to_string())
        .chain(listed.iter().cloned())
        .map(|model| ModelChoice::new(&model, &[]))
        .collect();
    aidp_agents::model_catalog::entry_catalog(
        entry,
        aidp_agents::model_catalog::merge_choices(Vec::new(), built_in),
        |model| ModelChoice::new(model, &[]),
    )
}

/// Runs `program --list-models` with `env`; none when it fails or outlasts its timeout (it is then killed).
pub fn list_models(program: &Path, env: &[(String, String)]) -> Option<Vec<String>> {
    let text = run_listing(program, &[LIST_MODELS_FLAG], env, LIST_MODELS_TIMEOUT)?;
    Some(parse_model_list(&text)).filter(|models| !models.is_empty())
}

#[cfg(test)]
#[path = "../tests/unit/gemini_catalog_tests.rs"]
mod tests;
