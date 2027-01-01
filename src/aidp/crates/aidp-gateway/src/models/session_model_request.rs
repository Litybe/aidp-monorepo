use crate::lenient_body::lenient;
use serde::Deserialize;

/// Body of `POST /api/sessions/:id/model`.
#[derive(Default, Deserialize)]
#[serde(default)]
pub struct SessionModelRequest {
    #[serde(deserialize_with = "lenient")]
    pub model: Option<String>,
    #[serde(deserialize_with = "lenient")]
    pub effort: Option<String>,
}
