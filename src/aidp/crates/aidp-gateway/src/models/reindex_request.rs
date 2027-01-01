use crate::lenient_body::lenient;
use serde::Deserialize;

/// Body of `POST /api/rag/reindex`.
#[derive(Default, Deserialize)]
#[serde(default)]
pub struct ReindexRequest {
    #[serde(deserialize_with = "lenient")]
    pub source: Option<String>,
    #[serde(deserialize_with = "lenient")]
    pub full: bool,
}
