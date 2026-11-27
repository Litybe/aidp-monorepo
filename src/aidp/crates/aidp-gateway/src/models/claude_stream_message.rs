use serde::Serialize;

use super::claude_stream_block::ClaudeStreamBlock;

/// The `message` of a stream-json assistant or user line.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ClaudeStreamMessage {
    pub content: Vec<ClaudeStreamBlock>,
}
