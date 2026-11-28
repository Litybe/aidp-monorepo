//! Translation of Claude Code stream-json lines into the provider-neutral events of the session pipeline.

use aidp_agents::{
    AgentEvent, ContextReading, McpConfiguration, QuotaUpdate, QuotaWindow, SessionInfo,
    TokenUsage, TurnReport,
};
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

use crate::mcp_provider::{redact, redact_protocol_value};
use crate::models::constants::claude_stream::*;
use crate::models::constants::session_profile::ASK_USER_QUESTION_TOOL;
use crate::models::enums::{ContentBlockType, ControlSubtype, StreamMessageType};

fn content_blocks(message: &Value) -> Vec<&Value> {
    message
        .get(FIELD_MESSAGE)
        .and_then(|inner| inner.get(FIELD_CONTENT))
        .and_then(Value::as_array)
        .map(|blocks| blocks.iter().collect())
        .unwrap_or_default()
}

/// Reads `field` of `value` as the enum `T`, or `None` when absent or not a variant of `T`.
fn field_as<T: DeserializeOwned>(value: &Value, field: &str) -> Option<T> {
    serde_json::from_value(value.get(field)?.clone()).ok()
}

fn text_of(block: &Value, field: &str) -> String {
    block
        .get(field)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

fn token_count(usage: &Value, field: &str) -> u64 {
    usage.get(field).and_then(Value::as_u64).unwrap_or(0)
}

fn tool_use_events(block: &Value) -> Vec<AgentEvent> {
    let id = text_of(block, FIELD_ID);
    let name = text_of(block, FIELD_NAME);
    let input = block.get(FIELD_INPUT).cloned().unwrap_or(Value::Null);
    if name == ASK_USER_QUESTION_TOOL {
        return vec![AgentEvent::Question {
            id,
            questions: questions_of(&input),
        }];
    }
    let mut events = Vec::new();
    if name == WORKFLOW_TOOL {
        events.push(AgentEvent::WorkflowToolUse { id: id.clone() });
    }
    events.push(AgentEvent::ToolUse { id, name, input });
    events
}

fn questions_of(input: &Value) -> Value {
    input
        .get(FIELD_QUESTIONS)
        .cloned()
        .unwrap_or_else(|| Value::Array(Vec::new()))
}

/// The context fill an assistant message reports; `None` for a sub-agent message or one without usage.
fn context_reading(message: &Value) -> Option<ContextReading> {
    if !message
        .get(FIELD_PARENT_TOOL_USE_ID)
        .is_none_or(Value::is_null)
    {
        return None;
    }
    let inner = message.get(FIELD_MESSAGE)?;
    let usage = inner.get(FIELD_USAGE)?;
    Some(ContextReading {
        tokens: token_count(usage, USAGE_INPUT)
            + token_count(usage, USAGE_CACHE_READ)
            + token_count(usage, USAGE_CACHE_CREATION),
        model: inner
            .get(FIELD_MODEL)
            .and_then(Value::as_str)
            .map(str::to_string),
    })
}

fn assistant_events(message: &Value) -> Vec<AgentEvent> {
    let mut events: Vec<AgentEvent> = context_reading(message)
        .map(AgentEvent::ContextUsage)
        .into_iter()
        .collect();
    for block in content_blocks(message) {
        match field_as::<ContentBlockType>(block, FIELD_TYPE) {
            Some(ContentBlockType::Text) => events.push(AgentEvent::Text {
                text: text_of(block, FIELD_TEXT),
            }),
            Some(ContentBlockType::Thinking) => events.push(AgentEvent::Thinking {
                text: text_of(block, FIELD_THINKING),
            }),
            Some(ContentBlockType::ToolUse) => events.extend(tool_use_events(block)),
            Some(ContentBlockType::ToolResult) | None => {}
        }
    }
    events.push(AgentEvent::MessageEnd);
    events
}

fn user_events(message: &Value) -> Vec<AgentEvent> {
    content_blocks(message)
        .into_iter()
        .filter(|block| field_as(block, FIELD_TYPE) == Some(ContentBlockType::ToolResult))
        .map(|block| AgentEvent::ToolResult {
            id: text_of(block, FIELD_TOOL_USE_ID),
            output: block.get(FIELD_CONTENT).cloned().unwrap_or(Value::Null),
            is_error: block
                .get(FIELD_IS_ERROR)
                .and_then(Value::as_bool)
                .unwrap_or(false),
        })
        .collect()
}

fn result_events(message: &Value) -> Vec<AgentEvent> {
    let mut events: Vec<AgentEvent> = message
        .get(FIELD_USAGE)
        .map(|usage| {
            AgentEvent::Usage(TokenUsage {
                input: token_count(usage, USAGE_INPUT),
                output: token_count(usage, USAGE_OUTPUT),
                cache_creation: token_count(usage, USAGE_CACHE_CREATION),
                cache_read: token_count(usage, USAGE_CACHE_READ),
            })
        })
        .into_iter()
        .collect();
    events.push(AgentEvent::TurnEnd(TurnReport {
        is_error: message
            .get(FIELD_IS_ERROR)
            .and_then(Value::as_bool)
            .unwrap_or(false),
        text: text_of(message, FIELD_RESULT),
        outcome: message
            .get(FIELD_SUBTYPE)
            .and_then(Value::as_str)
            .map(str::to_string),
        cost_usd: message.get(FIELD_TOTAL_COST_USD).and_then(Value::as_f64),
        duration_ms: message.get(FIELD_DURATION_MS).and_then(Value::as_u64),
    }));
    events
}

fn system_events(message: &Value) -> Vec<AgentEvent> {
    let subtype = message.get(FIELD_SUBTYPE).and_then(Value::as_str);
    let info = SessionInfo {
        session_id: message
            .get(FIELD_SESSION_ID)
            .and_then(Value::as_str)
            .map(str::to_string),
        model: message
            .get(FIELD_MODEL)
            .and_then(Value::as_str)
            .map(str::to_string),
        permission_mode: message
            .get(FIELD_PERMISSION_MODE)
            .and_then(Value::as_str)
            .map(str::to_string),
        tools: message.get(FIELD_TOOLS).cloned().unwrap_or(Value::Null),
    };
    if subtype == Some(INIT_SUBTYPE) {
        return vec![AgentEvent::SessionStarted(info)];
    }
    let mut events = vec![AgentEvent::SessionNotice {
        subtype: subtype.unwrap_or(DEFAULT_SYSTEM_SUBTYPE).to_string(),
        info,
    }];
    if subtype == Some(COMPACT_BOUNDARY_SUBTYPE) {
        events.push(AgentEvent::ContextCompacted);
    }
    events
}

fn quota_window(info: &Value, name: &str) -> Option<QuotaWindow> {
    let window = info.pointer(&format!("{WINDOW_POINTER_PREFIX}{name}"))?;
    Some(QuotaWindow {
        utilization: window
            .get(FIELD_UTILIZATION)
            .and_then(Value::as_f64)
            .unwrap_or(0.0),
        resets_at: window
            .get(FIELD_RESETS_AT)
            .and_then(Value::as_i64)
            .unwrap_or(0),
    })
}

fn rate_limit_events(message: &Value) -> Vec<AgentEvent> {
    let Some(info) = message.get(FIELD_RATE_LIMIT_INFO) else {
        return Vec::new();
    };
    vec![AgentEvent::RateLimit(QuotaUpdate {
        status: info
            .get(FIELD_STATUS)
            .and_then(Value::as_str)
            .unwrap_or(UNKNOWN_RATE_LIMIT_STATUS)
            .to_string(),
        is_using_overage: info
            .get(FIELD_IS_USING_OVERAGE)
            .and_then(Value::as_bool)
            .unwrap_or(false),
        short_window: quota_window(info, FIVE_HOUR_WINDOW),
        long_window: quota_window(info, SEVEN_DAY_WINDOW),
    })]
}

/// The id and input of a `can_use_tool` control request, or `None` for any other message.
pub(crate) fn permission_prompt(message: &Value) -> Option<(String, String, Value)> {
    let request = message.get(FIELD_REQUEST)?;
    if field_as(request, FIELD_SUBTYPE) != Some(ControlSubtype::CanUseTool) {
        return None;
    }
    Some((
        text_of(message, FIELD_REQUEST_ID),
        text_of(request, FIELD_TOOL_NAME),
        request.get(FIELD_INPUT).cloned().unwrap_or(Value::Null),
    ))
}

fn control_request_events(message: &Value) -> Vec<AgentEvent> {
    let mut events = vec![AgentEvent::Raw(message.clone())];
    if let Some((id, tool, input)) = permission_prompt(message) {
        events.push(if tool == ASK_USER_QUESTION_TOOL {
            AgentEvent::QuestionPermission {
                id,
                questions: questions_of(&input),
            }
        } else {
            AgentEvent::PermissionRequest { id, tool, input }
        });
    }
    events
}

/// Events of one parsed stream-json message; a line with no typed counterpart stays a raw line.
pub(crate) fn claude_message_events(message: &Value) -> Vec<AgentEvent> {
    match field_as(message, FIELD_TYPE) {
        Some(StreamMessageType::System) => system_events(message),
        Some(StreamMessageType::Assistant) => assistant_events(message),
        Some(StreamMessageType::User) => user_events(message),
        Some(StreamMessageType::Result) => result_events(message),
        Some(StreamMessageType::RateLimitEvent) => rate_limit_events(message),
        Some(StreamMessageType::ControlRequest) => control_request_events(message),
        Some(StreamMessageType::ControlResponse) | None => vec![AgentEvent::Raw(message.clone())],
    }
}

/// Events of one stdout line, with the values `configuration` hides redacted first.
/// A line that is not JSON becomes a log line.
pub fn claude_line_events(line: &str, configuration: Option<&McpConfiguration>) -> Vec<AgentEvent> {
    match serde_json::from_str::<Value>(line) {
        Ok(mut message) => {
            if configuration.is_some() {
                redact_protocol_value(configuration, &mut message);
            }
            claude_message_events(&message)
        }
        Err(_) => vec![AgentEvent::Log {
            text: redact(configuration, line),
        }],
    }
}

/// The permission entry a request event registers for the reply the provider sends later.
pub(crate) fn permission_entry(event: &AgentEvent) -> Option<(String, Value)> {
    match event {
        AgentEvent::PermissionRequest { id, input, .. } => Some((id.clone(), input.clone())),
        AgentEvent::QuestionPermission { id, questions } => Some((
            id.clone(),
            Value::Object(Map::from_iter([(
                FIELD_QUESTIONS.to_string(),
                questions.clone(),
            )])),
        )),
        _ => None,
    }
}

#[cfg(test)]
#[path = "../tests/unit/claude_events_tests.rs"]
mod tests;
