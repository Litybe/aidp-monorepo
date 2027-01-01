use crate::lenient_body::lenient;
use serde::Deserialize;

/// Body of `POST /api/tickets/:key/route`.
#[derive(Default, Deserialize)]
#[serde(default)]
pub struct TicketRouteRequest {
    #[serde(deserialize_with = "lenient")]
    pub service: Option<String>,
    #[serde(deserialize_with = "lenient")]
    pub template: Option<String>,
}
