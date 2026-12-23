//! Translation of Hermes CLI stream-json events into the neutral events of `aidp-agents`.
//! Checked against Hermes Agent 0.23.5: `init` carries no session id, the `result` carries it.

use aidp_agents::{AgentEvent, TokenUsage};
use aidp_provider_stdio::models::constants::child_process::INTERRUPTED_RESULT;
use aidp_provider_stdio::TurnTranslator;
use serde_json::Value;

use crate::models::constants::hermes_launch::{EXIT_ARGUMENTS, EXIT_RESUME_REFUSED};
use crate::models::constants::hermes_messages::{
    ARGUMENTS_MESSAGE_PREFIX, DISCARD_HINT_NO_ID, DISCARD_HINT_PREFIX, DISCARD_HINT_SUFFIX,
    EMPTY_ERROR_MESSAGE, EXIT_MESSAGE_PREFIX, FAILED_TURN_MESSAGE, NO_EXIT_CODE_MESSAGE,
    RESUME_REFUSED_MESSAGE,
};
use crate::models::constants::hermes_stream::{
    BYTE_ORDER_MARK, ERROR_SUBTYPE, INIT_SUBTYPE, INTERRUPTED_SUBTYPE, MESSAGE_SEPARATOR,
    SUCCESS_SUBTYPE, TOOL_ID_PREFIX,
};
use crate::models::enums::HermesEvent;
use crate::models::{HermesResult, HermesTokens, HermesTranslator};

fn usage_of(tokens: &HermesTokens) -> TokenUsage {
    TokenUsage {
        input: tokens.input,
        output: tokens.output,
        cache_creation: tokens.cache_write,
        cache_read: tokens.cache_read,
    }
}

/// The advice that follows a refused resume: discard the crashed session.
fn discard_hint(session_id: Option<&str>) -> String {
    format!(
        "{DISCARD_HINT_PREFIX}{}{DISCARD_HINT_SUFFIX}",
        session_id.unwrap_or(DISCARD_HINT_NO_ID)
    )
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

impl HermesTranslator {
    /// The assistant text gathered since the last tool or result, as one message.
    fn flush(&mut self) -> Vec<AgentEvent> {
        let text = std::mem::take(&mut self.pending_text);
        if text.trim().is_empty() {
            return Vec::new();
        }
        self.last_reply = text.trim_end().to_string();
        vec![AgentEvent::Text { text }]
    }

    fn event(&mut self, event: HermesEvent) -> Vec<AgentEvent> {
        match event {
            HermesEvent::Unknown | HermesEvent::Text { .. } => Vec::new(),
            HermesEvent::System {
                subtype,
                model,
                session_id,
            } => {
                if subtype != INIT_SUBTYPE {
                    return Vec::new();
                }
                let id = session_id.filter(|id| !id.is_empty());
                self.session_id.clone_from(&id);
                self.model.clone_from(&model);
                vec![AgentEvent::SessionStarted {
                    provider_session_id: id,
                    model,
                    permission_mode: None,
                    tools: Value::Null,
                }]
            }
            HermesEvent::ToolUse {
                name,
                tool_call_id,
                input,
            } => {
                self.tool_count += 1;
                let id = tool_call_id
                    .filter(|id| !id.is_empty())
                    .unwrap_or_else(|| format!("{TOOL_ID_PREFIX}{}", self.tool_count));
                self.open_tools.push((id.clone(), name.clone()));
                vec![AgentEvent::ToolUse { id, name, input }]
            }
            HermesEvent::ToolResult {
                name,
                tool_call_id,
                output,
                is_error,
            } => vec![self.tool_result(&name, tool_call_id.as_deref(), output, is_error)],
            HermesEvent::Result(result) => self.result(result),
        }
    }

    /// The result of a tool call, paired by its `tool_call_id`, else with the oldest open call of
    /// that name, else the oldest open call, else a call reported now.
    fn tool_result(
        &mut self,
        name: &str,
        call_id: Option<&str>,
        output: Value,
        is_error: bool,
    ) -> AgentEvent {
        let position = call_id
            .and_then(|call_id| self.open_tools.iter().position(|(id, _)| id == call_id))
            .or_else(|| self.open_tools.iter().position(|(_, open)| open == name))
            .or(if self.open_tools.is_empty() {
                None
            } else {
                Some(0)
            });
        let id = match position {
            Some(position) => self.open_tools.remove(position).0,
            None => {
                self.tool_count += 1;
                format!("{TOOL_ID_PREFIX}{}", self.tool_count)
            }
        };
        let output = match output {
            Value::String(_) => output,
            Value::Null => Value::String(String::new()),
            other => Value::String(other.to_string()),
        };
        AgentEvent::ToolResult {
            id,
            output,
            is_error,
        }
    }

    fn result(&mut self, result: HermesResult) -> Vec<AgentEvent> {
        let error = result.error.filter(|error| !error.trim().is_empty());
        let failed = result.exit_code != 0 || error.is_some();
        let announced = result.session_id.clone().filter(|id| !id.is_empty());
        let reply = if failed {
            let mut message = error
                .or_else(|| Some(result.text).filter(|text| !text.trim().is_empty()))
                .unwrap_or_else(|| EMPTY_ERROR_MESSAGE.to_string());
            if result.exit_code == EXIT_RESUME_REFUSED {
                let id = result.session_id.or_else(|| self.session_id.clone());
                message.push_str(&discard_hint(id.as_deref()));
            }
            message
        } else if result.text.is_empty() {
            self.last_reply.clone()
        } else {
            result.text
        };
        self.result_seen = true;
        self.result_failed |= failed;
        let mut events = Vec::new();
        if let Some(id) = announced.filter(|id| self.session_id.as_ref() != Some(id)) {
            self.session_id = Some(id.clone());
            events.push(AgentEvent::SessionStarted {
                provider_session_id: Some(id),
                model: self.model.clone(),
                permission_mode: None,
                tools: Value::Null,
            });
        }
        events.push(turn_ended(
            reply,
            failed,
            result.tokens.as_ref().map(usage_of),
            result.duration_ms,
        ));
        events
    }
}

impl TurnTranslator for HermesTranslator {
    /// The events of one stdout line: a line that is not JSON becomes a log line, a message
    /// that is not a known event is kept as it is. Text deltas wait for the next event.
    fn translate(&mut self, line: &str) -> Vec<AgentEvent> {
        let line = line.trim_start_matches(BYTE_ORDER_MARK);
        let parsed = serde_json::from_str::<Value>(line).ok();
        let event = parsed
            .as_ref()
            .and_then(|value| serde_json::from_value::<HermesEvent>(value.clone()).ok());
        if let Some(HermesEvent::Text { text }) = &event {
            self.pending_text.push_str(text);
            return Vec::new();
        }
        let mut events = self.flush();
        match (parsed, event) {
            (None, _) => events.push(AgentEvent::Log {
                line: line.to_string(),
            }),
            (Some(Value::String(text)), _) => events.push(AgentEvent::Log { line: text }),
            (Some(value), None | Some(HermesEvent::Unknown)) => {
                events.push(AgentEvent::Raw(value));
            }
            (Some(_), Some(event)) => events.extend(self.event(event)),
        }
        events
    }

    /// The events ending a turn the host cut off: pending text, then a failed turn with `message`.
    fn abort(&mut self, message: &str) -> Vec<AgentEvent> {
        let mut events = self.flush();
        if !self.result_seen {
            self.result_seen = true;
            self.result_failed = true;
            events.push(turn_ended(message.to_string(), true, None, None));
        }
        events
    }

    /// The events ending a turn the user interrupted: pending text, then a turn that did not fail.
    fn interrupted(&mut self) -> Vec<AgentEvent> {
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
    fn finish(&mut self, code: Option<i32>, silenced: bool, stderr_tail: &str) -> Vec<AgentEvent> {
        let mut events = self.flush();
        if silenced || self.result_failed || self.result_seen {
            return events;
        }
        let message = match code {
            Some(0) => FAILED_TURN_MESSAGE.to_string(),
            Some(code) => {
                let mut message = if code == EXIT_ARGUMENTS {
                    ARGUMENTS_MESSAGE_PREFIX.to_string()
                } else if code == EXIT_RESUME_REFUSED {
                    RESUME_REFUSED_MESSAGE.to_string()
                } else {
                    format!("{EXIT_MESSAGE_PREFIX} {code}")
                };
                let detail = stderr_tail.trim();
                if !detail.is_empty() {
                    message.push_str(MESSAGE_SEPARATOR);
                    message.push_str(detail);
                }
                if code == EXIT_RESUME_REFUSED {
                    message.push_str(&discard_hint(self.session_id.as_deref()));
                }
                message
            }
            None => NO_EXIT_CODE_MESSAGE.to_string(),
        };
        self.result_failed = true;
        events.push(turn_ended(message, true, None, None));
        events
    }

    /// True once a failed turn was reported, by the CLI or by its exit.
    fn failed(&self) -> bool {
        self.result_failed
    }

    /// True once a successful result was reported: the exit code no longer decides.
    fn succeeded(&self) -> bool {
        self.result_seen && !self.result_failed
    }
}

#[cfg(test)]
#[path = "../tests/unit/hermes_events_tests.rs"]
mod tests;
