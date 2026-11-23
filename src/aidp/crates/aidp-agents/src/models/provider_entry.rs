use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::enums::provider_runner::ProviderRunner;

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
}
