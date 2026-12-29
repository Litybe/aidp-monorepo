use super::mcp_workflow_row::McpWorkflowRow;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct McpWorkflowsView {
    pub workflows: Vec<McpWorkflowRow>,
}
