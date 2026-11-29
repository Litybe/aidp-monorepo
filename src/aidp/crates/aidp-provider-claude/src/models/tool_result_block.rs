use serde::Serialize;

use super::enums::ContentBlockType;

/// A tool result block of a user line: the answer to a tool call the agent made.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ToolResultBlock {
    #[serde(rename = "type")]
    pub block_type: ContentBlockType,
    pub tool_use_id: String,
    pub content: String,
}
