//! Translation of Antigravity CLI stream-json events into the neutral events of `aidp-agents`.

use aidp_agents::{AgentEvent, TokenUsage};
use aidp_provider_stdio::models::constants::child_process::INTERRUPTED_RESULT;
use aidp_provider_stdio::TurnTranslator;
use serde_json::Value;

use crate::models::constants::antigravity_launch::EXIT_ARGUMENTS;
use crate::models::constants::antigravity_messages::{
    ARGUMENTS_MESSAGE_PREFIX, EMPTY_ERROR_MESSAGE, EXIT_MESSAGE_PREFIX, FAILED_TURN_MESSAGE,
    NO_EXIT_CODE_MESSAGE,
};
use crate::models::constants::antigravity_stream::{
    BYTE_ORDER_MARK, ERROR_SUBTYPE, INTERRUPTED_SUBTYPE, MESSAGE_SEPARATOR, SUCCESS_SUBTYPE,
    TOOL_ID_PREFIX,
};
use crate::models::enums::{
    AntigravityEvent, AntigravityStatus, AntigravityStepState, AntigravityStepType,
};
use crate::models::{AntigravityResult, AntigravityStep, AntigravityTranslator, AntigravityUsage};

fn usage_of(usage: &AntigravityUsage) -> TokenUsage {
    TokenUsage {
        input: usage.input_tokens,
        output: usage.output_tokens,
        cache_creation: 0,
        cache_read: usage.cache_read_tokens,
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

impl AntigravityTranslator {
    /// The assistant text gathered since the last tool or result, as one message.
    fn flush(&mut self) -> Vec<AgentEvent> {
        let text = std::mem::take(&mut self.pending_text);
        if text.trim().is_empty() {
            return Vec::new();
        }
        self.last_reply = text.trim_end().to_string();
        vec![AgentEvent::Text { text }]
    }

    fn event(&mut self, event: AntigravityEvent) -> Vec<AgentEvent> {
        match event {
            AntigravityEvent::Unknown => Vec::new(),
            AntigravityEvent::Init {
                conversation_id,
                init,
            } => vec![AgentEvent::SessionStarted {
                provider_session_id: conversation_id.filter(|id| !id.is_empty()),
                model: init.model,
                permission_mode: None,
                tools: Value::Null,
            }],
            AntigravityEvent::StepUpdate { step_update } => self.step(step_update),
            AntigravityEvent::Result { result } => self.result(result),
        }
    }

    /// A tool step: the call is reported once per step, `DONE` and `ERROR` end it (and start it when
    /// no `ACTIVE` came first); other steps carry nothing.
    fn step(&mut self, step: AntigravityStep) -> Vec<AgentEvent> {
        if step.step_type != AntigravityStepType::Tool
            || step.state == AntigravityStepState::Unknown
        {
            return Vec::new();
        }
        let id = format!("{TOOL_ID_PREFIX}{}", step.step_index);
        let info = step.tool_info.unwrap_or_default();
        let mut events = Vec::new();
        if !self.tools_started.contains(&step.step_index) {
            self.tools_started.push(step.step_index);
            events.push(AgentEvent::ToolUse {
                id: id.clone(),
                name: step.tool_name.or(info.name).unwrap_or_default(),
                input: info.parameters,
            });
        }
        if step.state != AntigravityStepState::Active {
            let failed = step.state == AntigravityStepState::Error;
            let content = if failed {
                info.error.map(|error| error.message).unwrap_or_default()
            } else {
                info.output.unwrap_or_default()
            };
            events.push(AgentEvent::ToolResult {
                id,
                output: Value::String(content),
                is_error: failed,
            });
        }
        events
    }

    fn result(&mut self, result: AntigravityResult) -> Vec<AgentEvent> {
        let failed = result.status != AntigravityStatus::Success;
        let reply = if failed {
            result
                .error
                .filter(|error| !error.trim().is_empty())
                .unwrap_or_else(|| EMPTY_ERROR_MESSAGE.to_string())
        } else if result.response.is_empty() {
            self.last_reply.clone()
        } else {
            result.response
        };
        self.result_seen = true;
        self.result_failed |= failed;
        vec![turn_ended(
            reply,
            failed,
            result.usage.as_ref().map(usage_of),
            result
                .duration_seconds
                .map(|seconds| (seconds * 1000.0) as u64),
        )]
    }
}

impl TurnTranslator for AntigravityTranslator {
    /// The events of one stdout line: a line that is not JSON becomes a log line, a message
    /// that is not a known event is kept as it is. Assistant chunks wait for the next event.
    fn translate(&mut self, line: &str) -> Vec<AgentEvent> {
        let line = line.trim_start_matches(BYTE_ORDER_MARK);
        let parsed = serde_json::from_str::<Value>(line).ok();
        let event = parsed
            .as_ref()
            .and_then(|value| serde_json::from_value::<AntigravityEvent>(value.clone()).ok());
        if let Some(AntigravityEvent::StepUpdate { step_update }) = &event {
            if step_update.step_type == AntigravityStepType::AgentResponse {
                let mut events = Vec::new();
                if self.text_step != Some(step_update.step_index) {
                    events = self.flush();
                    self.text_step = Some(step_update.step_index);
                }
                if let Some(delta) = &step_update.text_delta {
                    self.pending_text.push_str(delta);
                }
                return events;
            }
        }
        let mut events = self.flush();
        match (parsed, event) {
            (None, _) => events.push(AgentEvent::Log {
                line: line.to_string(),
            }),
            (Some(Value::String(text)), _) => events.push(AgentEvent::Log { line: text }),
            (Some(value), None | Some(AntigravityEvent::Unknown)) => {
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
                } else {
                    format!("{EXIT_MESSAGE_PREFIX} {code}")
                };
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
#[path = "../tests/unit/antigravity_events_tests.rs"]
mod tests;
