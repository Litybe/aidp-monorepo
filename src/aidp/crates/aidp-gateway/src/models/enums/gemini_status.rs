use serde::Deserialize;

/// The `status` of a `tool_result` or `result` event of the Gemini CLI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GeminiStatus {
    Success,
    Error,
}
