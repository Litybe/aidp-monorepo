//! Model policy: `models: { <route>: { <stageId>: low|medium|high|fabulous } }` in `config.yaml` of the state directory,
//! frozen into the run at init so every re-emit compiles the same models.
//! Precedence per stage: CLI override, then the policy, then the template's `model:`.

use crate::models::constants::run_inputs::INPUT_ROUTE;
use crate::models::enums::ModelTier;
use crate::models::pipeline::{Pipeline, Stage};
use crate::models::run_state::RunState;
use std::collections::BTreeMap;
use std::path::Path;

/// Route, then stage id, then the tier that stage runs on.
pub type ModelPolicy = BTreeMap<String, BTreeMap<String, ModelTier>>;

/// Top-level key of the policy in the config file.
pub const MODELS_KEY: &str = "models";
const CLI_SEPARATOR: char = '=';

/// The policy of the config file `config_file`; a missing file yields an empty policy, an
/// unreadable or invalid one too, with a warning.
pub fn load_policy(config_file: &Path) -> ModelPolicy {
    let path = config_file.display();
    let text = match aidp_util::text::read_text_file(config_file) {
        Ok(text) => text,
        Err(error) => {
            if error.kind() != std::io::ErrorKind::NotFound {
                tracing::warn!(%error, %path, "unreadable config file, `models` policy ignored");
            }
            return ModelPolicy::new();
        }
    };
    let document = match serde_yaml::from_str::<serde_yaml::Value>(&text) {
        Ok(document) => document,
        Err(error) => {
            tracing::warn!(%error, %path, "invalid config file, `models` policy ignored");
            return ModelPolicy::new();
        }
    };
    let Some(models) = document.get(MODELS_KEY).cloned() else {
        return ModelPolicy::new();
    };
    serde_yaml::from_value(models).unwrap_or_else(|error| {
        tracing::warn!(%error, %path, "invalid `models` policy ignored");
        ModelPolicy::new()
    })
}

/// Parses repeated `stage=tier` command-line overrides.
pub fn parse_cli_overrides(specs: &[String]) -> Result<BTreeMap<String, ModelTier>, String> {
    let mut overrides = BTreeMap::new();
    for spec in specs {
        let (stage, tier) = spec
            .split_once(CLI_SEPARATOR)
            .filter(|(stage, _)| !stage.trim().is_empty())
            .ok_or_else(|| format!("`{spec}` must be stage=tier"))?;
        let tier: ModelTier = serde_yaml::from_str(tier.trim())
            .map_err(|_| format!("`{tier}` is not a model tier (low, medium, high, fabulous)"))?;
        overrides.insert(stage.trim().to_string(), tier);
    }
    Ok(overrides)
}

/// The route a run input names, lowercased.
pub fn route_of_inputs(inputs: &BTreeMap<String, serde_json::Value>) -> Option<String> {
    let route = inputs
        .get(INPUT_ROUTE)?
        .as_str()?
        .trim()
        .to_ascii_lowercase();
    (!route.is_empty()).then_some(route)
}

/// The stage overrides the policy sets for `route`; empty when the route is unknown or absent.
pub fn overrides_for(policy: &ModelPolicy, route: Option<&str>) -> BTreeMap<String, ModelTier> {
    route
        .and_then(|route| policy.get(route))
        .cloned()
        .unwrap_or_default()
}

/// Freezes the overrides of `state` (policy of `config_file`, then `cli`) and returns how many stages they pin.
pub fn apply(
    state: &mut RunState,
    config_file: Option<&Path>,
    cli: &BTreeMap<String, ModelTier>,
) -> usize {
    let route = route_of_inputs(&state.inputs);
    let mut overrides = config_file
        .map(|root| overrides_for(&load_policy(root), route.as_deref()))
        .unwrap_or_default();
    overrides.extend(cli.iter().map(|(stage, tier)| (stage.clone(), *tier)));
    state.model_overrides = overrides;
    state.model_overrides.len()
}

/// The tier `stage` runs on once `overrides` are applied.
pub fn effective_tier(stage: &Stage, overrides: &BTreeMap<String, ModelTier>) -> ModelTier {
    overrides
        .get(&stage.name)
        .copied()
        .or(stage.model)
        .unwrap_or(crate::models::constants::stage_defaults::DEFAULT_STAGE_MODEL)
}

/// The tier each top-level stage of `pipe` runs on once `overrides` are applied.
pub fn effective_tiers(
    pipe: &Pipeline,
    overrides: &BTreeMap<String, ModelTier>,
) -> Vec<(String, ModelTier)> {
    pipe.stages
        .iter()
        .map(|stage| (stage.name.clone(), effective_tier(stage, overrides)))
        .collect()
}

/// True when at least one top-level stage of `pipe` runs on opus or above.
pub fn is_heavy(pipe: &Pipeline, overrides: &BTreeMap<String, ModelTier>) -> bool {
    effective_tiers(pipe, overrides)
        .iter()
        .any(|(_, tier)| tier.is_heavy())
}

#[cfg(test)]
#[path = "../tests/unit/model_policy_tests.rs"]
mod tests;
