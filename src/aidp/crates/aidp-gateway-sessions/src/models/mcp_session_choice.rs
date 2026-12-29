use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// What one session changed of the defaults, and what its launch forbids.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct McpSessionChoice {
    /// The session was launched with the hub.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hub: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enabled: Option<BTreeSet<String>>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub denied_tools: BTreeMap<String, Vec<String>>,
}
