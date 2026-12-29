use crate::models::enums::agent_kind::AgentKind;
use crate::models::enums::agent_mcp_state::AgentMcpState;
use serde::Serialize;

/// How one agent sees one MCP server.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct AgentMcpStatus {
    pub agent: AgentKind,
    pub state: AgentMcpState,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub reason: Option<String>,
}
