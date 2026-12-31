use super::mcp_session_choice::McpSessionChoice;
use aidp_gateway_base::models::enums::mcp_workflow_kind::McpWorkflowKind;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct McpHubDocument {
    /// The lists name the hub like any server; older files had none and always ran it.
    #[serde(default)]
    pub hub_listed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub defaults: Option<BTreeSet<String>>,
    #[serde(default)]
    pub sessions: BTreeMap<String, McpSessionChoice>,
    /// The lists the user chose for a flow or a pipeline, replacing its rules and its `mcp:`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub workflows: BTreeMap<McpWorkflowKind, BTreeMap<String, BTreeSet<String>>>,
}
