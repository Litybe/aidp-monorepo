use serde::Serialize;

use super::enums::StreamMessageType;
use super::interrupt_request_body::InterruptRequestBody;

/// A stream-json control request line asking `claude` to interrupt its turn.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct InterruptRequestLine {
    #[serde(rename = "type")]
    pub message_type: StreamMessageType,
    pub request_id: String,
    pub request: InterruptRequestBody,
}
