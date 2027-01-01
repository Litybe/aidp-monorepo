use crate::lenient_body::lenient;
use serde::Deserialize;

/// Body of `POST /api/tickets/:key/start`.
#[derive(Default, Deserialize)]
#[serde(default)]
pub struct StartTicketRequest {
    #[serde(deserialize_with = "lenient")]
    pub force: bool,
    #[serde(deserialize_with = "lenient")]
    pub service: Option<String>,
    #[serde(deserialize_with = "lenient")]
    pub template: Option<String>,
    #[serde(deserialize_with = "lenient")]
    pub track: Option<String>,
    #[serde(deserialize_with = "lenient")]
    pub flow: Option<String>,
}
