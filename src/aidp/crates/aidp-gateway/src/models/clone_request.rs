use serde::Deserialize;

/// Body of `POST /api/projects/clone`.
#[derive(Deserialize, Debug)]
pub struct CloneRequest {
    #[serde(default)]
    pub repo: String,
}
