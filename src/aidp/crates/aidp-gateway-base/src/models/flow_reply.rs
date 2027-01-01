use crate::models::api_error::ApiError;
use crate::models::constants::http_status::STATUS_OK;
use serde_json::Value;

/// A status and a JSON body, handed to the HTTP layer to send.
#[derive(Debug, Clone, PartialEq)]
pub struct FlowReply {
    pub status: u16,
    pub body: Value,
}

impl FlowReply {
    /// A `200` carrying `body`.
    pub fn ok(body: Value) -> Self {
        FlowReply {
            status: STATUS_OK,
            body,
        }
    }
}

impl From<ApiError> for FlowReply {
    fn from(error: ApiError) -> Self {
        let (status, body) = error.reply();
        FlowReply { status, body }
    }
}
