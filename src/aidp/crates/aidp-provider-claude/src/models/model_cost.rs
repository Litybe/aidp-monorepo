use serde::Deserialize;

/// One model of a cost record's `modelUsage`.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct ModelCost {
    #[serde(rename = "costUSD")]
    #[serde(deserialize_with = "crate::claude_stream::lenient")]
    pub cost_usd: f64,
}
