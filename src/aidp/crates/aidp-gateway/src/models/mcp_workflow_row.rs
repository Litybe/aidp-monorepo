use aidp_gateway_base::models::enums::mcp_workflow_kind::McpWorkflowKind;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// The MCP servers of one flow or pipeline, and where each list comes from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct McpWorkflowRow {
    pub kind: McpWorkflowKind,
    pub id: String,
    pub rules: BTreeSet<String>,
    pub declared: BTreeSet<String>,
    /// The user's list, replacing the rules and the declared ones.
    #[serde(rename = "override")]
    pub chosen: Option<BTreeSet<String>>,
    pub effective: BTreeSet<String>,
    pub denied: BTreeSet<String>,
}
