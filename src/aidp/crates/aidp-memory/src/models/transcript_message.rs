use crate::lenient::or_default;
use crate::models::enums::transcript_content::TranscriptContent;
use serde::Deserialize;

/// The message of a transcript line.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct TranscriptMessage {
    #[serde(deserialize_with = "or_default")]
    pub content: Option<TranscriptContent>,
}
