use serde::Deserialize;

use super::acp_text::AcpText;

/// One piece of an agent message or thought.
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AcpChunk {
    #[serde(default, deserialize_with = "crate::lenient::field")]
    pub content: Option<AcpText>,
    #[serde(default, deserialize_with = "crate::lenient::field")]
    pub message_id: Option<String>,
}
