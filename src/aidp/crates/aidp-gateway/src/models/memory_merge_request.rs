use crate::lenient_body::lenient;
use serde::Deserialize;

/// Body of `POST /api/memory/:id/merge`.
#[derive(Default, Deserialize)]
#[serde(default)]
pub struct MemoryMergeRequest {
    #[serde(deserialize_with = "lenient")]
    pub into: Option<String>,
}
