use crate::models::transcript_message::TranscriptMessage;
use serde::Deserialize;

/// One JSON line of a transcript: a user record or the closing cost record.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TranscriptLine {
    #[serde(rename = "type")]
    pub kind: Option<String>,
    pub cwd: Option<String>,
    pub git_branch: Option<String>,
    pub timestamp: Option<String>,
    pub entrypoint: Option<String>,
    pub is_sidechain: Option<bool>,
    pub message: Option<TranscriptMessage>,
    #[serde(rename = "totalCostUSD")]
    pub total_cost_usd: Option<f64>,
    pub model_usage: Option<serde_json::Map<String, serde_json::Value>>,
}
