use serde::Deserialize;

/// Body of `POST /api/remote-sessions`.
#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct RemoteSessionRequest {
    pub project_id: String,
    #[serde(default)]
    pub name: Option<String>,
}
