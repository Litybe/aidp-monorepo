use serde::Deserialize;
use serde_json::Value;

use super::enums::acp_tool_status::AcpToolStatus;

/// A tool call, or its update; the `Value` fields are passed on as received.
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AcpToolCall {
    #[serde(default, deserialize_with = "crate::lenient::field")]
    pub tool_call_id: Option<String>,
    #[serde(default, deserialize_with = "crate::lenient::field")]
    pub title: Value,
    #[serde(default, deserialize_with = "crate::lenient::field")]
    pub kind: Value,
    #[serde(default, deserialize_with = "crate::lenient::field")]
    pub locations: Value,
    #[serde(default, deserialize_with = "crate::lenient::field")]
    pub content: Value,
    #[serde(default, deserialize_with = "crate::lenient::field")]
    pub raw_input: Value,
    #[serde(default, deserialize_with = "crate::lenient::field")]
    pub status: Option<AcpToolStatus>,
}
