use super::usage_cache_creation::UsageCacheCreation;
use serde::Deserialize;

/// The `usage` object of one transcript message.
#[derive(Deserialize, Default, Clone)]
pub struct UsageBlock {
    #[serde(default, deserialize_with = "crate::claude_stream::lenient")]
    pub input_tokens: u64,
    #[serde(default, deserialize_with = "crate::claude_stream::lenient")]
    pub output_tokens: u64,
    #[serde(default, deserialize_with = "crate::claude_stream::lenient")]
    pub cache_creation_input_tokens: u64,
    #[serde(default, deserialize_with = "crate::claude_stream::lenient")]
    pub cache_read_input_tokens: u64,
    #[serde(default, deserialize_with = "crate::claude_stream::lenient")]
    pub cache_creation: Option<UsageCacheCreation>,
}
