use crate::lenient::or_default;
use crate::models::transcript_tool_input::TranscriptToolInput;
use serde::Deserialize;

/// One block of a transcript message: a text or a tool call.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct TranscriptBlock {
    #[serde(rename = "type", deserialize_with = "or_default")]
    pub kind: Option<String>,
    #[serde(deserialize_with = "or_default")]
    pub text: Option<String>,
    #[serde(deserialize_with = "or_default")]
    pub name: Option<String>,
    #[serde(deserialize_with = "or_default")]
    pub input: TranscriptToolInput,
}
