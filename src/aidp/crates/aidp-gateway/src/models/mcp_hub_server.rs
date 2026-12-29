use super::enums::mcp_hub_state::McpHubState;
use super::mcp_hub_tool::McpHubTool;
use aidp_agents::McpTransport;
use serde::Serialize;

/// One server as `mcp_search` shows it: never its url, headers or environment.
#[derive(Debug, Serialize)]
pub struct McpHubServer {
    pub name: String,
    pub transport: McpTransport,
    pub state: McpHubState,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub problem: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tools: Option<Vec<McpHubTool>>,
    /// Matching tools left out of `tools`: the query has to be narrowed to see them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub omitted_tools: Option<usize>,
}
