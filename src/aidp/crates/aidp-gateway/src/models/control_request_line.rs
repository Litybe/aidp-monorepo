use serde::Serialize;

use super::control_request_body::ControlRequestBody;
use super::enums::StreamMessageType;

/// A stream-json control request line written to `claude`'s stdin.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ControlRequestLine {
    #[serde(rename = "type")]
    pub message_type: StreamMessageType,
    pub request_id: String,
    pub request: ControlRequestBody,
}
