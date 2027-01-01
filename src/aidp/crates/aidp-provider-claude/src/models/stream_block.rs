use crate::models::enums::ContentBlockType;
use serde::Deserialize;
use serde_json::Value;

/// One content block of a stream message.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct StreamBlock {
    #[serde(rename = "type")]
    #[serde(deserialize_with = "crate::claude_stream::lenient")]
    pub kind: Option<ContentBlockType>,
    #[serde(deserialize_with = "crate::claude_stream::lenient")]
    pub text: String,
    #[serde(deserialize_with = "crate::claude_stream::lenient")]
    pub thinking: String,
    #[serde(deserialize_with = "crate::claude_stream::lenient")]
    pub id: String,
    #[serde(deserialize_with = "crate::claude_stream::lenient")]
    pub name: String,
    pub input: Value,
    #[serde(deserialize_with = "crate::claude_stream::lenient")]
    pub tool_use_id: String,
    pub content: Value,
    #[serde(deserialize_with = "crate::claude_stream::lenient")]
    pub is_error: bool,
}
