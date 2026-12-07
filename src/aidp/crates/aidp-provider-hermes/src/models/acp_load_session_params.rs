use serde::Serialize;
use serde_json::Value;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AcpLoadSessionParams {
    pub cwd: String,
    pub session_id: String,
    pub mcp_servers: Vec<Value>,
}
