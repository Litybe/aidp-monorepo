use aidp_agents::McpTransport;
use serde::Deserialize;
use std::collections::BTreeMap;

/// Body of a server create or update; an omitted field keeps the stored value and an empty secret value keeps that key's stored value.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct McpServerUpsertRequest {
    pub transport: Option<McpTransport>,
    pub command: Option<String>,
    pub args: Option<Vec<String>>,
    pub url: Option<String>,
    pub env: Option<BTreeMap<String, String>>,
    pub headers: Option<BTreeMap<String, String>>,
    pub enabled: Option<bool>,
}
