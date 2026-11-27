use serde::Serialize;
use serde_json::Value;

use super::claude_stream_block::ClaudeStreamBlock;
use super::claude_stream_message::ClaudeStreamMessage;
use super::claude_stream_usage::ClaudeStreamUsage;
use super::constants::gemini::{ERROR_SUBTYPE, INIT_SUBTYPE, SUCCESS_SUBTYPE};
use super::enums::StreamMessageType;

/// A stream-json line in the shape the session pipeline reads from `claude`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ClaudeStreamLine {
    #[serde(rename = "type")]
    pub message_type: StreamMessageType,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subtype: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<ClaudeStreamMessage>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_error: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub usage: Option<ClaudeStreamUsage>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<u64>,
}

impl ClaudeStreamLine {
    fn empty(message_type: StreamMessageType) -> Self {
        Self {
            message_type,
            subtype: None,
            session_id: None,
            model: None,
            message: None,
            is_error: None,
            result: None,
            usage: None,
            duration_ms: None,
        }
    }

    pub fn init(session_id: Option<String>, model: Option<String>) -> Self {
        Self {
            subtype: Some(INIT_SUBTYPE),
            session_id,
            model,
            ..Self::empty(StreamMessageType::System)
        }
    }

    pub fn assistant(block: ClaudeStreamBlock) -> Self {
        Self {
            message: Some(ClaudeStreamMessage {
                content: vec![block],
            }),
            ..Self::empty(StreamMessageType::Assistant)
        }
    }

    pub fn user(block: ClaudeStreamBlock) -> Self {
        Self {
            message: Some(ClaudeStreamMessage {
                content: vec![block],
            }),
            ..Self::empty(StreamMessageType::User)
        }
    }

    /// A turn end: `reply` is the final text, or the failure message when `failed`.
    pub fn result(
        reply: String,
        failed: bool,
        usage: Option<ClaudeStreamUsage>,
        duration_ms: Option<u64>,
    ) -> Self {
        Self {
            subtype: Some(if failed {
                ERROR_SUBTYPE
            } else {
                SUCCESS_SUBTYPE
            }),
            is_error: Some(failed),
            result: Some(reply),
            usage,
            duration_ms,
            ..Self::empty(StreamMessageType::Result)
        }
    }

    /// The JSON the pipeline reads.
    pub fn to_value(&self) -> Value {
        serde_json::to_value(self).unwrap_or(Value::Null)
    }
}
