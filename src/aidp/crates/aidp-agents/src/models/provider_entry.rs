use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::constants::routing::ENDPOINT_ENV_KEYS;
use super::enums::provider_runner::ProviderRunner;
use super::enums::unenforced_rules::UnenforcedRules;

/// Per-provider settings: executable, fixed args, tier-to-model mapping, and for an alias of a
/// built-in runner the runner and the environment its sessions get.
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
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub env: BTreeMap<String, String>,
    /// What a runner that cannot enforce a deny rule does with a launch carrying one.
    #[serde(default, skip_serializing_if = "UnenforcedRules::is_refuse")]
    pub unenforced_rules: UnenforcedRules,
}

impl ProviderEntry {
    /// True when the entry gives its sessions an endpoint or credential of their own.
    pub fn overrides_endpoint(&self) -> bool {
        ENDPOINT_ENV_KEYS
            .iter()
            .any(|key| self.env.contains_key(*key))
    }
}
