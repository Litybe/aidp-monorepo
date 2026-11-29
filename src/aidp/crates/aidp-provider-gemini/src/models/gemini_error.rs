use serde::Deserialize;

/// The `error` object of a failed `tool_result` or `result` event.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct GeminiError {
    #[serde(default)]
    pub message: String,
}
