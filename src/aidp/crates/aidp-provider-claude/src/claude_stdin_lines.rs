//! The JSON lines written to the stdin of a `claude` session.

use aidp_agents::models::enums::agent_error::AgentError;
use serde::Serialize;

use crate::models::enums::{ControlSubtype, MessageRole, StreamMessageType};
use crate::models::{
    ControlResponseBody, ControlResponseLine, PermissionDecision, ReplyContent, UserMessageBody,
    UserStreamMessage,
};

/// `value` as one newline-terminated JSON line.
pub(crate) fn line<T: Serialize>(value: &T) -> Result<String, AgentError> {
    let mut text = serde_json::to_string(value).map_err(std::io::Error::other)?;
    text.push('\n');
    Ok(text)
}

/// The line carrying `content` as a user message.
pub(crate) fn user_line(content: ReplyContent) -> Result<String, AgentError> {
    line(&UserStreamMessage {
        message_type: StreamMessageType::User,
        message: UserMessageBody {
            role: MessageRole::User,
            content,
        },
    })
}

/// The line answering the control request `request_id` with `response`.
pub(crate) fn control_response(
    request_id: &str,
    response: PermissionDecision,
) -> Result<String, AgentError> {
    line(&ControlResponseLine {
        message_type: StreamMessageType::ControlResponse,
        response: ControlResponseBody {
            subtype: ControlSubtype::Success,
            request_id: request_id.to_string(),
            response,
        },
    })
}
