use super::usage_block::UsageBlock;
use serde::Deserialize;

/// The message of a sub-agent transcript line, with its model and prompt text.
#[derive(Deserialize)]
pub struct UsageRootMessage {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
    /// A plain string on the first line of a sub-agent transcript, never a list of content blocks.
    #[serde(default)]
    pub content: Option<String>,
    #[serde(default)]
    pub usage: Option<UsageBlock>,
}
