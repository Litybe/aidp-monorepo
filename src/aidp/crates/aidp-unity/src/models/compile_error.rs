use super::lenient::or_default;
use serde::Deserialize;

/// One error of a compile result.
#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct CompileError {
    #[serde(deserialize_with = "or_default")]
    pub message: String,
    #[serde(deserialize_with = "or_default")]
    pub file: Option<String>,
    #[serde(deserialize_with = "or_default")]
    pub line: Option<u32>,
}
