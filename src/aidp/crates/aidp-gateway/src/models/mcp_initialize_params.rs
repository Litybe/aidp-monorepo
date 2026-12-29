use super::mcp_client_info::McpClientInfo;
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Serialize)]
pub struct McpInitializeParams {
    #[serde(rename = "protocolVersion")]
    pub protocol_version: &'static str,
    pub capabilities: BTreeMap<String, String>,
    #[serde(rename = "clientInfo")]
    pub client_info: McpClientInfo,
}
