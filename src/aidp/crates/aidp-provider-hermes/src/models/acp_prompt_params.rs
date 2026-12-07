use serde::Serialize;

use super::acp_text_block::AcpTextBlock;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AcpPromptParams {
    pub session_id: String,
    pub prompt: Vec<AcpTextBlock>,
}
