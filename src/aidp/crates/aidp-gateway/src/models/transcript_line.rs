use crate::models::transcript_message::TranscriptMessage;
use aidp_provider_claude::models::enums::StreamMessageType;
use serde::Deserialize;

/// One JSON line of a Claude Code transcript file.
#[derive(Debug, Deserialize)]
pub struct TranscriptLine {
    #[serde(rename = "type")]
    pub kind: Option<StreamMessageType>,
    pub message: Option<TranscriptMessage>,
}
