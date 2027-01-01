use crate::lenient_body::lenient;
use serde::Deserialize;

/// Body of `POST /api/tickets/:key/status`.
#[derive(Default, Deserialize)]
#[serde(default)]
pub struct TicketStatusRequest {
    #[serde(deserialize_with = "lenient")]
    pub status: Option<String>,
    #[serde(deserialize_with = "lenient")]
    pub reason: Option<String>,
    #[serde(deserialize_with = "lenient")]
    pub force: bool,
    #[serde(deserialize_with = "lenient")]
    pub phase: Option<String>,
}
