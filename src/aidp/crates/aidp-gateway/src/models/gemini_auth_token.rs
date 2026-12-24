use serde::Deserialize;

/// The part of a Gemini `auth_tokens` answer the daemon reads.
#[derive(Deserialize)]
pub struct GeminiAuthToken {
    pub name: String,
}
