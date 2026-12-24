use serde::Serialize;

/// Body of a Gemini `auth_tokens` request; the expiry keeps Google's default.
#[derive(Serialize)]
pub struct GeminiAuthTokenRequest {
    /// How many sessions the token may open.
    pub uses: u32,
}
