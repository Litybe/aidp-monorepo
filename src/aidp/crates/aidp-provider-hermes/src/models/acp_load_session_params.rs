use super::acp_mcp_server::AcpMcpServer;
use serde::Serialize;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AcpLoadSessionParams {
    pub cwd: String,
    pub session_id: String,
    pub mcp_servers: Vec<AcpMcpServer>,
}
