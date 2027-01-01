use serde::Deserialize;
use serde_json::Value;

/// The windows of a rate limit line.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct StreamRateWindows {
    #[serde(deserialize_with = "crate::claude_stream::present")]
    pub five_hour: Option<Value>,
    #[serde(deserialize_with = "crate::claude_stream::present")]
    pub seven_day: Option<Value>,
}
