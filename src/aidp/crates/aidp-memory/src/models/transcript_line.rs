use crate::lenient::or_default;
use crate::models::transcript_message::TranscriptMessage;
use serde::Deserialize;

/// The fields of one transcript line that a session journal reads.
#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct TranscriptLine {
    #[serde(rename = "type", deserialize_with = "or_default")]
    pub kind: Option<String>,
    #[serde(deserialize_with = "or_default")]
    pub is_sidechain: Option<bool>,
    #[serde(deserialize_with = "or_default")]
    pub is_meta: Option<bool>,
    #[serde(deserialize_with = "or_default")]
    pub session_id: Option<String>,
    #[serde(deserialize_with = "or_default")]
    pub git_branch: Option<String>,
    #[serde(deserialize_with = "or_default")]
    pub timestamp: Option<String>,
    #[serde(deserialize_with = "or_default")]
    pub message: TranscriptMessage,
}
