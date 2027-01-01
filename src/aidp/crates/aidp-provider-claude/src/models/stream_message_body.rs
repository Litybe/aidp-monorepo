use serde::Deserialize;
use serde_json::Value;

/// The `message` of an assistant or user line.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct StreamMessageBody {
    pub content: Value,
    #[serde(deserialize_with = "crate::claude_stream::lenient")]
    pub model: Option<String>,
    #[serde(deserialize_with = "crate::claude_stream::present")]
    pub usage: Option<Value>,
}
