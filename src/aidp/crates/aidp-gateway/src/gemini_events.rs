//! Translation of Gemini CLI stream-json events into the provider-neutral events of the session pipeline.

use aidp_agents::{AgentEvent, SessionInfo, TokenUsage, TurnReport};
use serde_json::Value;

use crate::models::constants::gemini::{
    AUTHENTICATION_MESSAGE, EMPTY_ERROR_MESSAGE, ERROR_SUBTYPE, EXIT_AUTHENTICATION,
    EXIT_MESSAGE_PREFIX, LOG_PREFIX, MESSAGE_SEPARATOR, NO_EXIT_CODE_MESSAGE, SUCCESS_SUBTYPE,
};
use crate::models::enums::{GeminiEvent, GeminiRole, GeminiStatus};
use crate::models::gemini_error::GeminiError;
use crate::models::gemini_stats::GeminiStats;
use crate::models::gemini_translator::GeminiTranslator;

/// The last `count` characters of `text`, for a failure message.
pub(crate) fn tail_chars(text: &str, count: usize) -> String {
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

/// The events of a turn end: its usage when the CLI reported stats, then the turn itself.
fn turn_events(
    text: String,
    failed: bool,
    usage: Option<TokenUsage>,
    duration_ms: Option<u64>,
) -> Vec<AgentEvent> {
    let mut events: Vec<AgentEvent> = usage.map(AgentEvent::Usage).into_iter().collect();
    events.push(AgentEvent::TurnEnd(TurnReport {
        is_error: failed,
        text,
        outcome: Some(
            if failed {
                ERROR_SUBTYPE
            } else {
                SUCCESS_SUBTYPE
            }
            .to_string(),
        ),
        cost_usd: None,
        duration_ms,
    }));
    events
}

impl GeminiTranslator {
    /// The assistant text gathered since the last tool or result, as one message.
    fn flush(&mut self) -> Vec<AgentEvent> {
        if self.pending_text.is_empty() {
            return Vec::new();
        }
        let text = std::mem::take(&mut self.pending_text);
        self.last_reply.clone_from(&text);
        vec![AgentEvent::Text { text }, AgentEvent::MessageEnd]
    }

    /// The events of one stdout line; a line that is not an event becomes a log line.
    pub fn translate(&mut self, line: &str) -> Vec<AgentEvent> {
        let Ok(event) = serde_json::from_str::<GeminiEvent>(line) else {
            let mut events = self.flush();
            events.push(AgentEvent::Log {
                text: line.to_string(),
            });
            return events;
        };
        match event {
            GeminiEvent::Message {
                role: GeminiRole::Assistant,
                content,
            } => {
                self.pending_text.push_str(&content);
                Vec::new()
            }
            GeminiEvent::Message { .. } | GeminiEvent::Unknown => Vec::new(),
            GeminiEvent::Init { session_id, model } => {
                let mut events = self.flush();
                events.push(AgentEvent::SessionStarted(SessionInfo {
                    session_id,
                    model,
                    permission_mode: None,
                    tools: Value::Null,
                }));
                events
            }
            GeminiEvent::ToolUse {
                tool_name,
                tool_id,
                parameters,
            } => {
                let mut events = self.flush();
                events.push(AgentEvent::ToolUse {
                    id: tool_id,
                    name: tool_name,
                    input: parameters,
                });
                events.push(AgentEvent::MessageEnd);
                events
            }
            GeminiEvent::ToolResult {
                tool_id,
                status,
                output,
                error,
            } => {
                let failed = status == GeminiStatus::Error;
                let content = match (failed, output) {
                    (true, _) => error_message(error),
                    (false, output) => output.unwrap_or_default(),
                };
                let mut events = self.flush();
                events.push(AgentEvent::ToolResult {
                    id: tool_id,
                    output: Value::String(content),
                    is_error: failed,
                });
                events
            }
            GeminiEvent::Error { severity, message } => {
                let mut events = self.flush();
                events.push(AgentEvent::Log {
                    text: format!(
                        "{LOG_PREFIX} {}{MESSAGE_SEPARATOR}{message}",
                        severity.as_str()
                    ),
                });
                events
            }
            GeminiEvent::Result {
                status,
                error,
                stats,
            } => {
                let mut events = self.flush();
                let failed = status == GeminiStatus::Error;
                let reply = if failed {
                    error_message(error)
                } else {
                    self.last_reply.clone()
                };
                self.result_failed |= failed;
                events.extend(turn_events(
                    reply,
                    failed,
                    stats.as_ref().map(usage_of),
                    stats.map(|stats| stats.duration_ms),
                ));
                events
            }
        }
    }

    /// The events closing a run that exited with `code`: pending text, then the failure as a
    /// turn end unless the CLI already reported one or the run was cancelled.
    pub fn finish(
        &mut self,
        code: Option<i32>,
        cancelled: bool,
        stderr_tail: &str,
    ) -> Vec<AgentEvent> {
        let mut events = self.flush();
        if cancelled || code == Some(0) || self.result_failed {
            return events;
        }
        let message = match code {
            Some(EXIT_AUTHENTICATION) => AUTHENTICATION_MESSAGE.to_string(),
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
        events.extend(turn_events(message, true, None, None));
        events
    }
}

#[cfg(test)]
#[path = "../tests/unit/gemini_events_tests.rs"]
mod tests;
