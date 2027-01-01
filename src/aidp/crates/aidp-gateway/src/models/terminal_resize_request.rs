use crate::lenient_body::lenient;
use serde::Deserialize;

/// Body of `POST /api/terminals/:id/resize`.
#[derive(Default, Deserialize)]
#[serde(default)]
pub struct TerminalResizeRequest {
    #[serde(deserialize_with = "lenient")]
    pub cols: Option<u16>,
    #[serde(deserialize_with = "lenient")]
    pub rows: Option<u16>,
}
