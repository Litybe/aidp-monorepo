//! Translation of Hermes CLI stream-json events into the neutral events of `aidp-agents`.
//! Checked against Hermes Agent 0.23.5: `init` carries no session id, the `result` carries it.

use aidp_agents::models::enums::turn_subtype::TurnSubtype;
use aidp_agents::{models::token_usage::TokenUsage, AgentEvent};
use aidp_provider_stdio::models::enums::exit_turn::ExitTurn;
use aidp_provider_stdio::models::reply_state::ReplyState;
use aidp_provider_stdio::turn_events::{turn_ended, with_detail};
use aidp_provider_stdio::TurnTranslator;
use serde_json::Value;

use crate::models::constants::hermes_launch::{EXIT_ARGUMENTS, EXIT_RESUME_REFUSED};
use crate::models::constants::hermes_messages::{
    ARGUMENTS_MESSAGE_PREFIX, EMPTY_ERROR_MESSAGE, EXIT_MESSAGE_PREFIX, FAILED_TURN_MESSAGE,
    NO_EXIT_CODE_MESSAGE, RESUME_REFUSED_MESSAGE,
};
use crate::models::constants::hermes_stream::TOOL_ID_PREFIX;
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
    let id = session_id.unwrap_or("<session id>");
    format!("; run `hermes sessions discard {id} --yes` to start over")
}

impl HermesTranslator {
    fn translated(&mut self, event: HermesEvent) -> Vec<AgentEvent> {
        match event {
            HermesEvent::Unknown | HermesEvent::Text { .. } => Vec::new(),
            HermesEvent::System {
                subtype,
                model,
                session_id,
            } => {
                if subtype != TurnSubtype::Init.as_str() {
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
            self.reply.last_reply.clone()
        } else {
            result.text
        };
        self.reply.result_seen = true;
        self.reply.result_failed |= failed;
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
    type Event = HermesEvent;

    fn reply(&self) -> &ReplyState {
        &self.reply
    }

    fn reply_mut(&mut self) -> &mut ReplyState {
        &mut self.reply
    }

    fn chunk(&mut self, event: &HermesEvent) -> Option<Vec<AgentEvent>> {
        let HermesEvent::Text { text } = event else {
            return None;
        };
        self.reply.pending_text.push_str(text);
        Some(Vec::new())
    }

    fn event(&mut self, event: HermesEvent) -> Option<Vec<AgentEvent>> {
        match event {
            HermesEvent::Unknown => None,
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
                let message = if code == EXIT_ARGUMENTS {
                    ARGUMENTS_MESSAGE_PREFIX.to_string()
                } else if code == EXIT_RESUME_REFUSED {
                    RESUME_REFUSED_MESSAGE.to_string()
                } else {
                    format!("{EXIT_MESSAGE_PREFIX} {code}")
                };
                let mut message = with_detail(message, stderr_tail);
                if code == EXIT_RESUME_REFUSED {
                    message.push_str(&discard_hint(self.session_id.as_deref()));
                }
                message
            }
            None => NO_EXIT_CODE_MESSAGE.to_string(),
        }))
    }
}

#[cfg(test)]
#[path = "../tests/unit/hermes_events_tests.rs"]
mod tests;
