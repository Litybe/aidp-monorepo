use serde::Deserialize;
use serde_json::Value;

use super::enums::acp_stop_reason::AcpStopReason;

/// The result of `session/prompt`.
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AcpPromptResult {
    #[serde(default, deserialize_with = "crate::lenient::field")]
    pub stop_reason: Option<AcpStopReason>,
    #[serde(default, deserialize_with = "crate::lenient::field")]
    pub usage: Value,
}
