use serde::Serialize;
use serde_json::Value;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AcpNewSessionParams {
    pub cwd: String,
    pub mcp_servers: Vec<Value>,
}
