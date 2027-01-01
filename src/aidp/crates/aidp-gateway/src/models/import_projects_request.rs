use aidp_gateway_sessions::projects::Project;
use serde::Deserialize;

/// Body of `POST /api/projects/import`.
#[derive(Default, Deserialize)]
#[serde(default)]
pub struct ImportProjectsRequest {
    pub projects: Vec<Project>,
}
