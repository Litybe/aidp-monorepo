use super::mcp_session_choice::McpSessionChoice;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct McpHubDocument {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub defaults: Option<BTreeSet<String>>,
    #[serde(default)]
    pub sessions: BTreeMap<String, McpSessionChoice>,
}
