use serde::Serialize;

use super::enums::ContentBlockType;

/// The answer to a tool call, written to `claude`'s stdin as a content block.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ToolResultBlock {
    #[serde(rename = "type")]
    pub block_type: ContentBlockType,
    pub tool_use_id: String,
    pub content: String,
}
