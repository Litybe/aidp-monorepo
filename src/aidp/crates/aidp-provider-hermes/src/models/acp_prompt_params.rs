use serde::Serialize;

use super::enums::AcpPromptBlock;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AcpPromptParams {
    pub session_id: String,
    pub prompt: Vec<AcpPromptBlock>,
}
