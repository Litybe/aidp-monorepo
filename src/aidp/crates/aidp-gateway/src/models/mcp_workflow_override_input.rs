use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// `null` gives the workflow back its rules and its `mcp:`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct McpWorkflowOverrideInput {
    pub enabled: Option<BTreeSet<String>>,
}
