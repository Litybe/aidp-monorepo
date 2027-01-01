use crate::lenient::or_default;
use serde::Deserialize;

/// The inputs of a tool call that name an edited file or a shell command.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct TranscriptToolInput {
    #[serde(deserialize_with = "or_default")]
    pub file_path: Option<String>,
    #[serde(deserialize_with = "or_default")]
    pub notebook_path: Option<String>,
    #[serde(deserialize_with = "or_default")]
    pub command: Option<String>,
}
