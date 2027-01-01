use serde::Serialize;

/// What `show` reports in a JSON format.
#[derive(Serialize)]
pub(crate) struct ShowReply {
    pub ticket: serde_json::Value,
    pub body: String,
}
