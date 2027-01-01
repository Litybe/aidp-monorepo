use serde::Deserialize;

/// One window of a rate limit line.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct StreamRateWindow {
    #[serde(deserialize_with = "crate::claude_stream::lenient")]
    pub utilization: f64,
    #[serde(rename = "resetsAt")]
    #[serde(deserialize_with = "crate::claude_stream::lenient")]
    pub resets_at: i64,
}
