use serde::{Deserialize, Serialize};

/// Which definitions a list of MCP servers belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum McpWorkflowKind {
    Flow,
    Pipeline,
}
