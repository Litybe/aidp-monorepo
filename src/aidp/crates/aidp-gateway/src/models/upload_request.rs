use crate::lenient_body::lenient;
use serde::Deserialize;

/// Body of `POST /api/sessions/:id/files`.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct UploadRequest {
    #[serde(deserialize_with = "lenient")]
    pub filename: String,
    #[serde(deserialize_with = "lenient")]
    pub data_base64: String,
}
