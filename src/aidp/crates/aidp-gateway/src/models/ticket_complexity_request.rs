use crate::lenient_body::lenient;
use serde::Deserialize;

/// Body of `POST /api/tickets/:key/complexity`.
#[derive(Default, Deserialize)]
#[serde(default)]
pub struct TicketComplexityRequest {
    #[serde(deserialize_with = "lenient")]
    pub complexity: Option<String>,
}
