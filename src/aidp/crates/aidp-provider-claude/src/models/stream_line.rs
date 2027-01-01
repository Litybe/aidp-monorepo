use crate::models::enums::StreamMessageType;
use serde::Deserialize;
use serde_json::Value;

/// The top-level keys of one stream-json line, whatever its type.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct StreamLine {
    #[serde(rename = "type")]
    #[serde(deserialize_with = "crate::claude_stream::lenient")]
    pub kind: Option<StreamMessageType>,
    #[serde(deserialize_with = "crate::claude_stream::lenient")]
    pub subtype: Option<String>,
    #[serde(deserialize_with = "crate::claude_stream::lenient")]
    pub session_id: Option<String>,
    #[serde(deserialize_with = "crate::claude_stream::lenient")]
    pub model: Option<String>,
    #[serde(rename = "permissionMode")]
    #[serde(deserialize_with = "crate::claude_stream::lenient")]
    pub permission_mode: Option<String>,
    pub tools: Value,
    #[serde(deserialize_with = "crate::claude_stream::present")]
    pub slash_commands: Option<Value>,
    #[serde(deserialize_with = "crate::claude_stream::present")]
    pub skills: Option<Value>,
    #[serde(deserialize_with = "crate::claude_stream::present")]
    pub mcp_servers: Option<Value>,
    #[serde(deserialize_with = "crate::claude_stream::present")]
    pub agents: Option<Value>,
    pub parent_tool_use_id: Value,
    pub message: Value,
    #[serde(deserialize_with = "crate::claude_stream::lenient")]
    pub is_error: bool,
    #[serde(deserialize_with = "crate::claude_stream::lenient")]
    pub result: String,
    #[serde(deserialize_with = "crate::claude_stream::lenient")]
    pub total_cost_usd: Option<f64>,
    #[serde(deserialize_with = "crate::claude_stream::lenient")]
    pub duration_ms: Option<u64>,
    #[serde(deserialize_with = "crate::claude_stream::present")]
    pub usage: Option<Value>,
    #[serde(deserialize_with = "crate::claude_stream::present")]
    pub rate_limit_info: Option<Value>,
    #[serde(deserialize_with = "crate::claude_stream::lenient")]
    pub request_id: String,
    pub request: Value,
}
