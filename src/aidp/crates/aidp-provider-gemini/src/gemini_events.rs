//! Translation of Gemini CLI stream-json events into the neutral events of `aidp-agents`.

use aidp_agents::{AgentEvent, TokenUsage};
use serde_json::Value;

use crate::models::constants::gemini_launch::{EXIT_AUTHENTICATION, EXIT_UNTRUSTED_WORKSPACE};
use crate::models::constants::gemini_messages::{
    AUTHENTICATION_MESSAGE, EMPTY_ERROR_MESSAGE, EXIT_MESSAGE_PREFIX, FAILED_TURN_MESSAGE,
    INTERRUPTED_RESULT, NO_EXIT_CODE_MESSAGE, UNTRUSTED_WORKSPACE_MESSAGE,
};
use crate::models::constants::gemini_stream::{
    ERROR_SUBTYPE, INTERRUPTED_SUBTYPE, LOG_PREFIX, MESSAGE_SEPARATOR, SUCCESS_SUBTYPE,
};
use crate::models::enums::{GeminiEvent, GeminiRole, GeminiSeverity, GeminiStatus};
use crate::models::{GeminiError, GeminiStats, GeminiTranslator};

/// The last `count` characters of `text`, for a failure message.
pub fn tail_chars(text: &str, count: usize) -> String {
    let characters: Vec<char> = text.chars().collect();
    characters[characters.len().saturating_sub(count)..]
        .iter()
        .collect()
}

fn error_message(error: Option<GeminiError>) -> String {
    error
        .map(|error| error.message)
        .filter(|message| !message.trim().is_empty())
        .unwrap_or_else(|| EMPTY_ERROR_MESSAGE.to_string())
}

fn usage_of(stats: &GeminiStats) -> TokenUsage {
    TokenUsage {
        input: stats.fresh_input(),
        output: stats.output_tokens,
        cache_creation: 0,
        cache_read: stats.cached,
    }
}

fn turn_ended(
    result: String,
    failed: bool,
    usage: Option<TokenUsage>,
    duration_ms: Option<u64>,
) -> AgentEvent {
    AgentEvent::TurnEnded {
        is_error: failed,
        subtype: Some(
            if failed {
                ERROR_SUBTYPE
            } else {
                SUCCESS_SUBTYPE
            }
            .to_string(),
        ),
        result,
        cost_usd: None,
        usage,
        duration_ms,
    }
}

impl GeminiTranslator {
    /// The assistant text gathered since the last tool or result, as one message.
    fn flush(&mut self) -> Vec<AgentEvent> {
        if self.pending_text.is_empty() {
            return Vec::new();
        }
        let text = std::mem::take(&mut self.pending_text);
        self.last_reply.clone_from(&text);
        vec![AgentEvent::Text { text }]
    }

    /// The events of one stdout line: a line that is not JSON becomes a log line, a message
    /// that is not a known event is kept as it is. Assistant chunks wait for the next event.
    pub fn translate(&mut self, line: &str) -> Vec<AgentEvent> {
        let parsed = serde_json::from_str::<Value>(line).ok();
        let event = parsed
            .as_ref()
            .and_then(|value| serde_json::from_value::<GeminiEvent>(value.clone()).ok());
        if let Some(GeminiEvent::Message { role, content }) = &event {
            if *role == GeminiRole::Assistant {
                self.worked = true;
                self.pending_text.push_str(content);
            }
            return Vec::new();
        }
        let mut events = self.flush();
        match (parsed, event) {
            (None, _) => events.push(AgentEvent::Log {
                line: line.to_string(),
            }),
            (Some(Value::String(text)), _) => events.push(AgentEvent::Log { line: text }),
            (Some(value), None | Some(GeminiEvent::Unknown)) => events.push(AgentEvent::Raw(value)),
            (Some(_), Some(event)) => events.extend(self.event(event)),
        }
        events
    }

    fn event(&mut self, event: GeminiEvent) -> Vec<AgentEvent> {
        match event {
            GeminiEvent::Message { .. } | GeminiEvent::Unknown => Vec::new(),
            GeminiEvent::Init { session_id, model } => vec![AgentEvent::SessionStarted {
                provider_session_id: session_id,
                model,
                permission_mode: None,
                tools: Value::Null,
            }],
            GeminiEvent::ToolUse {
                tool_name,
                tool_id,
                parameters,
            } => {
                self.worked = true;
                vec![AgentEvent::ToolUse {
                    id: tool_id,
                    name: tool_name,
                    input: parameters,
                }]
            }
            GeminiEvent::ToolResult {
                tool_id,
                status,
                output,
                error,
            } => {
                let failed = status == GeminiStatus::Error;
                let content = if failed {
                    error_message(error)
                } else {
                    output.unwrap_or_default()
                };
                vec![AgentEvent::ToolResult {
                    id: tool_id,
                    output: Value::String(content),
                    is_error: failed,
                }]
            }
            GeminiEvent::Error { severity, message } => {
                if severity == GeminiSeverity::Error {
                    self.last_error = Some(message.clone());
                }
                vec![AgentEvent::Log {
                    line: format!(
                        "{LOG_PREFIX} {}{MESSAGE_SEPARATOR}{message}",
                        severity.as_str()
                    ),
                }]
            }
            GeminiEvent::Result {
                status,
                error,
                stats,
            } => {
                let failed = status == GeminiStatus::Error;
                let reply = if failed {
                    error_message(error)
                } else {
                    self.last_reply.clone()
                };
                self.result_seen = true;
                self.result_failed |= failed;
                vec![turn_ended(
                    reply,
                    failed,
                    stats.as_ref().map(usage_of),
                    stats.map(|stats| stats.duration_ms),
                )]
            }
        }
    }

    /// The events ending a turn the host cut off: pending text, then a failed turn with `message`.
    pub fn abort(&mut self, message: &str) -> Vec<AgentEvent> {
        let mut events = self.flush();
        if !self.result_seen {
            self.result_seen = true;
            self.result_failed = true;
            events.push(turn_ended(message.to_string(), true, None, None));
        }
        events
    }

    /// The events ending a turn the user interrupted: pending text, then a turn that did not fail.
    pub fn interrupted(&mut self) -> Vec<AgentEvent> {
        let mut events = self.flush();
        if !self.result_seen {
            self.result_seen = true;
            events.push(AgentEvent::TurnEnded {
                is_error: false,
                subtype: Some(INTERRUPTED_SUBTYPE.to_string()),
                result: INTERRUPTED_RESULT.to_string(),
                cost_usd: None,
                usage: None,
                duration_ms: None,
            });
        }
        events
    }

    /// The events closing a process that exited with `code`: pending text, then the turn end the
    /// CLI did not report. `silenced` (a cancel or an interrupt) adds none.
    pub fn finish(
        &mut self,
        code: Option<i32>,
        silenced: bool,
        stderr_tail: &str,
    ) -> Vec<AgentEvent> {
        let mut events = self.flush();
        if silenced || self.result_failed {
            return events;
        }
        let message = match code {
            Some(0) if self.result_seen => return events,
            Some(0) if self.last_error.is_some() || !self.worked => self
                .last_error
                .clone()
                .unwrap_or_else(|| FAILED_TURN_MESSAGE.to_string()),
            Some(0) => {
                self.result_seen = true;
                events.push(turn_ended(self.last_reply.clone(), false, None, None));
                return events;
            }
            Some(EXIT_AUTHENTICATION) => AUTHENTICATION_MESSAGE.to_string(),
            Some(EXIT_UNTRUSTED_WORKSPACE) => UNTRUSTED_WORKSPACE_MESSAGE.to_string(),
            Some(code) => {
                let mut message = format!("{EXIT_MESSAGE_PREFIX} {code}");
                let detail = stderr_tail.trim();
                if !detail.is_empty() {
                    message.push_str(MESSAGE_SEPARATOR);
                    message.push_str(detail);
                }
                message
            }
            None => NO_EXIT_CODE_MESSAGE.to_string(),
        };
        self.result_failed = true;
        events.push(turn_ended(message, true, None, None));
        events
    }
}

#[cfg(test)]
#[path = "../tests/unit/gemini_events_tests.rs"]
mod tests;
