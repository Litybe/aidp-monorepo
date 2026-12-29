use crate::models::agent_mcp_status::AgentMcpStatus;
use aidp_agents::McpTransport;
use serde::Serialize;

/// One MCP server, merged by name across the agent configurations; no secret value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct AgentMcpServer {
    pub name: String,
    pub transport: McpTransport,
    /// Command and arguments, or URL without query nor credentials; secrets masked.
    pub target: String,
    /// Empty when only the daemon registry declares the server.
    pub agents: Vec<AgentMcpStatus>,
    /// Absent when unknown.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub tools: Option<Vec<String>>,
}
