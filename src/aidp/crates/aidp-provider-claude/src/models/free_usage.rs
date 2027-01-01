//! The body of a FreeLLMAPI `/v1/usage` reply.

use crate::models::free_usage_key::FreeUsageKey;
use serde::Deserialize;

/// The body of a FreeLLMAPI `/v1/usage` reply.
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct FreeUsage {
    #[serde(deserialize_with = "crate::claude_stream::lenient")]
    pub month: Option<String>,
    #[serde(deserialize_with = "crate::claude_stream::lenient")]
    pub by_key: Option<Vec<FreeUsageKey>>,
    #[serde(deserialize_with = "crate::claude_stream::lenient")]
    pub requests: u64,
    #[serde(deserialize_with = "crate::claude_stream::lenient")]
    pub tokens: u64,
    #[serde(deserialize_with = "crate::claude_stream::lenient")]
    pub resets_at: Option<String>,
}
