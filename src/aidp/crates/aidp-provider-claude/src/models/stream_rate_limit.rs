use serde::Deserialize;
use serde_json::Value;

/// The `rate_limit_info` of a rate limit line.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct StreamRateLimit {
    #[serde(deserialize_with = "crate::claude_stream::lenient")]
    pub status: Option<String>,
    #[serde(rename = "isUsingOverage")]
    #[serde(deserialize_with = "crate::claude_stream::lenient")]
    pub is_using_overage: bool,
    #[serde(rename = "unifiedWindows")]
    pub unified_windows: Value,
}
