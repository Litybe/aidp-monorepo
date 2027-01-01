use aidp_agents::models::json_rpc_error::JsonRpcError;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// One JSON-RPC 2.0 message exchanged with an upstream server, either way.
#[derive(Default, Serialize, Deserialize)]
pub struct McpMessage {
    #[serde(default)]
    pub jsonrpc: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub method: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub params: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<JsonRpcError>,
}
