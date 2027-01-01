use crate::lenient_body::lenient;
use serde::Deserialize;

/// Body of `POST /api/terminals/:id/input`; `b64` wins over `text`.
#[derive(Default, Deserialize)]
#[serde(default)]
pub struct TerminalInputRequest {
    #[serde(deserialize_with = "lenient")]
    pub b64: Option<String>,
    #[serde(deserialize_with = "lenient")]
    pub text: Option<String>,
}
