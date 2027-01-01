use crate::lenient_body::lenient;
use serde::Deserialize;
use serde_json::Value;

/// Body of `POST /api/tickets/local`.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct NewTicketRequest {
    #[serde(deserialize_with = "lenient")]
    pub service: Option<String>,
    #[serde(deserialize_with = "lenient")]
    pub summary: Option<String>,
    #[serde(deserialize_with = "lenient")]
    pub allow_unknown_service: bool,
    #[serde(deserialize_with = "lenient")]
    #[serde(rename = "type")]
    pub issue_type: Option<String>,
    #[serde(deserialize_with = "lenient")]
    pub priority: Option<String>,
    #[serde(deserialize_with = "lenient")]
    pub track: Option<String>,
    #[serde(deserialize_with = "lenient")]
    pub template: Option<String>,
    #[serde(deserialize_with = "lenient")]
    pub epic: Option<String>,
    #[serde(deserialize_with = "lenient")]
    pub labels: Vec<Value>,
    #[serde(deserialize_with = "lenient")]
    pub body: Option<String>,
}
