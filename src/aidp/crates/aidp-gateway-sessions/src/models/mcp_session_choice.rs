use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// What one session changed of the defaults, and what its launch forbids.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct McpSessionChoice {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enabled: Option<BTreeSet<String>>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub denied_tools: BTreeMap<String, Vec<String>>,
}
