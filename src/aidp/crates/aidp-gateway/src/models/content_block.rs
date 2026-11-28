use serde::Serialize;

use super::image_block::ImageBlock;
use super::text_block::TextBlock;
use super::tool_result_block::ToolResultBlock;

/// One block of a user message: text, an image or a tool result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum ContentBlock {
    Text(TextBlock),
    Image(ImageBlock),
    ToolResult(ToolResultBlock),
}
