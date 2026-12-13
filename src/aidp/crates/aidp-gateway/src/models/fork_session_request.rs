use serde::Deserialize;

/// Body of `POST /api/sessions/:id/fork`.
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForkSessionRequest {
    pub turn: Option<u32>,
    pub prompt: Option<String>,
}
