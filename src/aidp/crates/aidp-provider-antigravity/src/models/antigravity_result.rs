use serde::Deserialize;

use super::enums::AntigravityStatus;

/// Token counters of a `result` event.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct AntigravityUsage {
    #[serde(default)]
    pub input_tokens: u64,
    #[serde(default)]
    pub output_tokens: u64,
    #[serde(default)]
    pub cache_read_tokens: u64,
}

/// The `result` object that ends a turn; `error` explains a status other than `SUCCESS`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct AntigravityResult {
    pub status: AntigravityStatus,
    #[serde(default)]
    pub response: String,
    #[serde(default)]
    pub error: Option<String>,
    #[serde(default)]
    pub duration_seconds: Option<f64>,
    #[serde(default)]
    pub usage: Option<AntigravityUsage>,
}
