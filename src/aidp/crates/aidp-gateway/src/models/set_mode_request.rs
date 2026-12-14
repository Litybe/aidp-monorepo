use serde::Deserialize;

/// Body of `POST /api/sessions/:id/mode`: switches between `plan` and `build` modes.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetModeRequest {
    pub mode: String,
    #[serde(default)]
    pub prompt: Option<String>,
}
