use super::usage_block::UsageBlock;
use serde::Deserialize;

/// The message of a sub-agent transcript line, with its model and prompt text.
#[derive(Deserialize)]
pub struct UsageRootMessage {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
    /// A string on the first line of a sub-agent transcript, a list of content blocks on the others.
    #[serde(default)]
    pub content: Option<serde_json::Value>,
    #[serde(default)]
    pub usage: Option<UsageBlock>,
}
