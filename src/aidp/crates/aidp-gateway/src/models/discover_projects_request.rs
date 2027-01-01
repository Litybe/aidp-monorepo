use crate::lenient_body::lenient;
use serde::Deserialize;
use serde_json::Value;

/// Body of `POST /api/projects/discover`.
#[derive(Default, Deserialize)]
#[serde(default)]
pub struct DiscoverProjectsRequest {
    #[serde(deserialize_with = "lenient")]
    pub roots: Vec<Value>,
}
