use aidp_api_types::RewindMode;
use serde::Deserialize;

/// Body of `POST /api/sessions/:id/rewind`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RewindRequest {
    pub turn: u32,
    #[serde(default)]
    pub mode: RewindMode,
}
