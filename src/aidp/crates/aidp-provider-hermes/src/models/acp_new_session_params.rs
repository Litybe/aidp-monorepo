use super::acp_mcp_server::AcpMcpServer;
use serde::Serialize;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AcpNewSessionParams {
    pub cwd: String,
    pub mcp_servers: Vec<AcpMcpServer>,
}
