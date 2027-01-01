use crate::lenient_body::lenient;
use serde::Deserialize;

/// Body of `POST /api/projects`.
#[derive(Default, Deserialize)]
#[serde(default)]
pub struct AddProjectRequest {
    #[serde(deserialize_with = "lenient")]
    pub path: Option<String>,
}
