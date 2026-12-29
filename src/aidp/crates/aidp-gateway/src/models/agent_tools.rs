use crate::models::agent_command::AgentCommand;
use crate::models::agent_mcp_server::AgentMcpServer;
use crate::models::agent_skill::AgentSkill;
use serde::Serialize;

/// What the agents of this machine can use from one directory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct AgentTools {
    pub mcp_servers: Vec<AgentMcpServer>,
    pub skills: Vec<AgentSkill>,
    pub commands: Vec<AgentCommand>,
}
