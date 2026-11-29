use std::collections::BTreeMap;

use serde::Deserialize;

use super::provider_env_from_input::ProviderEnvFromInput;
use super::provider_env_input::ProviderEnvInput;

/// One provider of a `PUT`; probe, cooldown and `builtin` fields sent back by a page are ignored.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct ProviderInput {
    pub id: String,
    pub runner: Option<String>,
    pub program: Option<String>,
    pub args: Option<Vec<String>>,
    pub models: BTreeMap<String, String>,
    pub env: Vec<ProviderEnvInput>,
    #[serde(rename = "envFrom")]
    pub env_from: Option<Vec<ProviderEnvFromInput>>,
    #[serde(rename = "unenforcedRules")]
    pub unenforced_rules: Option<String>,
}
