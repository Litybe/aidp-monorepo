use super::mcp_hub_tool::McpHubTool;
use serde::Deserialize;

/// One page of an upstream `tools/list`.
#[derive(Deserialize)]
pub struct McpToolsPage {
    pub tools: Vec<McpHubTool>,
    #[serde(default, rename = "nextCursor")]
    pub next_cursor: Option<String>,
}
