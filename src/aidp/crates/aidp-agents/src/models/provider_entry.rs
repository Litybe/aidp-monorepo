use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::constants::provider_config::MISSING_ENV_SOURCE;
use super::enums::agent_error::AgentError;
use super::enums::provider_runner::ProviderRunner;
use super::enums::unenforced_rules::UnenforcedRules;
use super::model_choice::ModelChoice;
use super::model_price::ModelPrice;

/// Per-provider settings: executable, fixed args, tier-to-model mapping and, for an alias of a
/// built-in runner, the runner and the environment its sessions get.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderEntry {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub program: Option<String>,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub models: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner: Option<ProviderRunner>,
    /// Literal variables of every session of the id; a secret here sits in clear in the config.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub env: BTreeMap<String, String>,
    /// Child variable name to the name of a variable of the daemon's environment, read at launch.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub env_from: BTreeMap<String, String>,
    /// What a launch carrying restrictions the runner cannot enforce does: refuse (default) or run with a warning.
    #[serde(default, skip_serializing_if = "UnenforcedRules::is_refuse")]
    pub unenforced_rules: UnenforcedRules,
    /// Model id to USD per million tokens; a model absent here is not priced by this entry.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub prices: BTreeMap<String, ModelPrice>,
    /// The models a new session may pick, with their efforts; replaces the runner's built-in list when set.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub catalog: Vec<ModelChoice>,
}

impl ProviderEntry {
    /// The names of every variable the entry sets, literal or read from the daemon.
    pub fn env_names(&self) -> impl Iterator<Item = &str> {
        self.env
            .keys()
            .chain(self.env_from.keys())
            .map(String::as_str)
    }

    /// `env` plus each `env_from` variable read through `lookup`. A source that is missing or
    /// empty is an error naming it, never an empty value; no value appears in an error.
    pub fn resolved_env(
        &self,
        id: &str,
        lookup: impl Fn(&str) -> Option<String>,
    ) -> Result<BTreeMap<String, String>, AgentError> {
        let mut resolved = self.env.clone();
        for (target, source) in &self.env_from {
            let value = lookup(source)
                .filter(|value| !value.is_empty())
                .ok_or_else(|| {
                    AgentError::Config(format!(
                        "provider `{id}`: variable `{source}` for `{target}` {MISSING_ENV_SOURCE}"
                    ))
                })?;
            resolved.insert(target.clone(), value);
        }
        Ok(resolved)
    }
}
