use serde::Serialize;

/// The `usage` of a stream-json result line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ClaudeStreamUsage {
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cache_read_input_tokens: u64,
    pub cache_creation_input_tokens: u64,
}
