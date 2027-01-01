//! Translation of Gemini CLI stream-json events into the neutral events of `aidp-agents`.

use aidp_agents::{models::token_usage::TokenUsage, AgentEvent};
use aidp_provider_stdio::models::constants::child_process::MESSAGE_SEPARATOR;
use aidp_provider_stdio::models::enums::exit_turn::ExitTurn;
use aidp_provider_stdio::models::reply_state::ReplyState;
use aidp_provider_stdio::turn_events::{turn_ended, with_detail};
use aidp_provider_stdio::TurnTranslator;
use serde_json::Value;

use crate::models::constants::gemini_launch::{EXIT_AUTHENTICATION, EXIT_UNTRUSTED_WORKSPACE};
use crate::models::constants::gemini_messages::{
    AUTHENTICATION_MESSAGE, EMPTY_ERROR_MESSAGE, EXIT_MESSAGE_PREFIX, FAILED_TURN_MESSAGE,
    NO_EXIT_CODE_MESSAGE, UNTRUSTED_WORKSPACE_MESSAGE,
};
use crate::models::constants::gemini_stream::LOG_PREFIX;
use crate::models::enums::{GeminiEvent, GeminiRole, GeminiSeverity, GeminiStatus};
use crate::models::{GeminiError, GeminiStats, GeminiTranslator};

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

impl GeminiTranslator {
    fn translated(&mut self, event: GeminiEvent) -> Vec<AgentEvent> {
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
                    self.reply.last_reply.clone()
                };
                self.reply.result_seen = true;
                self.reply.result_failed |= failed;
                vec![turn_ended(
                    reply,
                    failed,
                    stats.as_ref().map(usage_of),
                    stats.map(|stats| stats.duration_ms),
                )]
            }
        }
    }
}

impl TurnTranslator for GeminiTranslator {
    type Event = GeminiEvent;

    const TRIMS_REPLY: bool = false;

    fn reply(&self) -> &ReplyState {
        &self.reply
    }

    fn reply_mut(&mut self) -> &mut ReplyState {
        &mut self.reply
    }

    fn chunk(&mut self, event: &GeminiEvent) -> Option<Vec<AgentEvent>> {
        let GeminiEvent::Message { role, content } = event else {
            return None;
        };
        if *role == GeminiRole::Assistant {
            self.worked = true;
            self.reply.pending_text.push_str(content);
        }
        Some(Vec::new())
    }

    fn event(&mut self, event: GeminiEvent) -> Option<Vec<AgentEvent>> {
        match event {
            GeminiEvent::Unknown => None,
            event => Some(self.translated(event)),
        }
    }

    fn exit_turn(&mut self, code: Option<i32>, stderr_tail: &str) -> Option<ExitTurn> {
        Some(match code {
            Some(0) if self.reply.result_seen => return None,
            Some(0) if self.last_error.is_some() || !self.worked => ExitTurn::Failed(
                self.last_error
                    .clone()
                    .unwrap_or_else(|| FAILED_TURN_MESSAGE.to_string()),
            ),
            Some(0) => ExitTurn::Reply(self.reply.last_reply.clone()),
            Some(EXIT_AUTHENTICATION) => ExitTurn::Failed(AUTHENTICATION_MESSAGE.to_string()),
            Some(EXIT_UNTRUSTED_WORKSPACE) => {
                ExitTurn::Failed(UNTRUSTED_WORKSPACE_MESSAGE.to_string())
            }
            Some(code) => ExitTurn::Failed(with_detail(
                format!("{EXIT_MESSAGE_PREFIX} {code}"),
                stderr_tail,
            )),
            None => ExitTurn::Failed(NO_EXIT_CODE_MESSAGE.to_string()),
        })
    }

    /// The exit code still decides, even after a successful result.
    fn succeeded(&self) -> bool {
        false
    }
}

#[cfg(test)]
#[path = "../tests/unit/gemini_events_tests.rs"]
mod tests;
