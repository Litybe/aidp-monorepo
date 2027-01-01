use crate::models::enums::ControlSubtype;
use serde::Deserialize;
use serde_json::Value;

/// The `request` of a control line.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct StreamControlRequest {
    #[serde(deserialize_with = "crate::claude_stream::lenient")]
    pub subtype: Option<ControlSubtype>,
    #[serde(deserialize_with = "crate::claude_stream::lenient")]
    pub tool_name: String,
    pub input: Value,
}
