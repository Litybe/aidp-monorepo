//! The caps of one key of a FreeLLMAPI usage.

use serde::Deserialize;

/// The caps of one key of a FreeLLMAPI usage.
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct FreeUsageKey {
    #[serde(deserialize_with = "crate::claude_stream::lenient")]
    pub request_cap: Option<u64>,
    #[serde(deserialize_with = "crate::claude_stream::lenient")]
    pub token_cap: Option<u64>,
}
