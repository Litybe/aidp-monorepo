//! Translation of Antigravity CLI stream-json events into the neutral events of `aidp-agents`.

use aidp_agents::{models::token_usage::TokenUsage, AgentEvent};
use aidp_provider_stdio::models::enums::exit_turn::ExitTurn;
use aidp_provider_stdio::models::reply_state::ReplyState;
use aidp_provider_stdio::turn_events::{turn_ended, with_detail};
use aidp_provider_stdio::TurnTranslator;
use serde_json::Value;

use crate::models::constants::antigravity_launch::EXIT_ARGUMENTS;
use crate::models::constants::antigravity_messages::{
    ARGUMENTS_MESSAGE_PREFIX, EMPTY_ERROR_MESSAGE, EXIT_MESSAGE_PREFIX, FAILED_TURN_MESSAGE,
    NO_EXIT_CODE_MESSAGE,
};
use crate::models::constants::antigravity_stream::TOOL_ID_PREFIX;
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

impl AntigravityTranslator {
    fn translated(&mut self, event: AntigravityEvent) -> Vec<AgentEvent> {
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
            self.reply.last_reply.clone()
        } else {
            result.response
        };
        self.reply.result_seen = true;
        self.reply.result_failed |= failed;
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
    type Event = AntigravityEvent;

    fn reply(&self) -> &ReplyState {
        &self.reply
    }

    fn reply_mut(&mut self) -> &mut ReplyState {
        &mut self.reply
    }

    fn chunk(&mut self, event: &AntigravityEvent) -> Option<Vec<AgentEvent>> {
        let AntigravityEvent::StepUpdate { step_update } = event else {
            return None;
        };
        if step_update.step_type != AntigravityStepType::AgentResponse {
            return None;
        }
        let mut events = Vec::new();
        if self.text_step != Some(step_update.step_index) {
            events = self.flush();
            self.text_step = Some(step_update.step_index);
        }
        if let Some(delta) = &step_update.text_delta {
            self.reply.pending_text.push_str(delta);
        }
        Some(events)
    }

    fn event(&mut self, event: AntigravityEvent) -> Option<Vec<AgentEvent>> {
        match event {
            AntigravityEvent::Unknown => None,
            event => Some(self.translated(event)),
        }
    }

    fn exit_turn(&mut self, code: Option<i32>, stderr_tail: &str) -> Option<ExitTurn> {
        if self.reply.result_seen {
            return None;
        }
        Some(ExitTurn::Failed(match code {
            Some(0) => FAILED_TURN_MESSAGE.to_string(),
            Some(code) => {
                let head = if code == EXIT_ARGUMENTS {
                    ARGUMENTS_MESSAGE_PREFIX.to_string()
                } else {
                    format!("{EXIT_MESSAGE_PREFIX} {code}")
                };
                with_detail(head, stderr_tail)
            }
            None => NO_EXIT_CODE_MESSAGE.to_string(),
        }))
    }
}

#[cfg(test)]
#[path = "../tests/unit/antigravity_events_tests.rs"]
mod tests;
