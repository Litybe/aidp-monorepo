use serde::Deserialize;

use super::hermes_tokens::HermesTokens;

/// The terminal `result` event: `exit_code` equals the process exit code, `error` explains a failure.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct HermesResult {
    #[serde(default)]
    pub session_id: Option<String>,
    #[serde(default)]
    pub exit_code: i32,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub tokens: Option<HermesTokens>,
    #[serde(default)]
    pub duration_ms: Option<u64>,
    #[serde(default)]
    pub error: Option<String>,
}
