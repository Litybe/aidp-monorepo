use crate::lenient_body::lenient;
use crate::projects::Project;
use serde::Deserialize;

/// Body of `POST /api/projects/import`.
#[derive(Default, Deserialize)]
#[serde(default)]
pub struct ImportProjectsRequest {
    #[serde(deserialize_with = "lenient")]
    pub projects: Vec<Project>,
}
