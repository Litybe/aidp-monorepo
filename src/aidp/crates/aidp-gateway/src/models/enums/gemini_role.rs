use serde::Deserialize;

/// The `role` of a `message` event of the Gemini CLI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GeminiRole {
    User,
    Assistant,
}
