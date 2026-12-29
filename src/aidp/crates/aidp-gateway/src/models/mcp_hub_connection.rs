use super::mcp_hub_tool::McpHubTool;
use crate::mcp_upstream::McpUpstream;

pub struct McpHubConnection {
    pub upstream: Box<dyn McpUpstream>,
    pub tools: Option<Vec<McpHubTool>>,
}
