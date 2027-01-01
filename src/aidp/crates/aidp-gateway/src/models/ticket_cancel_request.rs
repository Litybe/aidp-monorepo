use crate::lenient_body::lenient;
use serde::Deserialize;

/// Body of `POST /api/tickets/:key/cancel`.
#[derive(Default, Deserialize)]
#[serde(default)]
pub struct TicketCancelRequest {
    #[serde(deserialize_with = "lenient")]
    pub reason: Option<String>,
}
