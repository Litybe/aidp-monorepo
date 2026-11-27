//! Translation of Gemini CLI stream-json events into the Claude-shaped lines of the session pipeline.

use aidp_agents::AgentEvent;
use serde_json::Value;

use crate::claude_provider::normalized_events;
use crate::models::claude_stream_block::ClaudeStreamBlock;
use crate::models::claude_stream_line::ClaudeStreamLine;
use crate::models::claude_stream_usage::ClaudeStreamUsage;
use crate::models::constants::gemini::{
    AUTHENTICATION_MESSAGE, EMPTY_ERROR_MESSAGE, EXIT_AUTHENTICATION, EXIT_MESSAGE_PREFIX,
    LOG_PREFIX, MESSAGE_SEPARATOR, NO_EXIT_CODE_MESSAGE,
};
use crate::models::enums::{GeminiEvent, GeminiRole, GeminiStatus};
use crate::models::gemini_error::GeminiError;
use crate::models::gemini_stats::GeminiStats;
use crate::models::gemini_translator::GeminiTranslator;

/// The raw line first, then the events the provider contract normalizes it into.
fn events_of(line: &ClaudeStreamLine) -> Vec<AgentEvent> {
    let value = line.to_value();
    let mut events = vec![AgentEvent::Raw(value.clone())];
    events.extend(normalized_events(&value));
    events
}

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

fn usage_of(stats: &GeminiStats) -> ClaudeStreamUsage {
    ClaudeStreamUsage {
        input_tokens: stats.fresh_input(),
        output_tokens: stats.output_tokens,
        cache_read_input_tokens: stats.cached,
        cache_creation_input_tokens: 0,
    }
}

impl GeminiTranslator {
    /// The assistant text gathered since the last tool or result, as one text block.
    fn flush(&mut self) -> Vec<AgentEvent> {
        if self.pending_text.is_empty() {
            return Vec::new();
        }
        let text = std::mem::take(&mut self.pending_text);
        self.last_reply.clone_from(&text);
        events_of(&ClaudeStreamLine::assistant(ClaudeStreamBlock::text(text)))
    }

    /// The events of one stdout line; a line that is not an event becomes a raw log string.
    pub fn translate(&mut self, line: &str) -> Vec<AgentEvent> {
        let Ok(event) = serde_json::from_str::<GeminiEvent>(line) else {
            let mut events = self.flush();
            events.push(AgentEvent::Raw(Value::String(line.to_string())));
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
                events.extend(events_of(&ClaudeStreamLine::init(session_id, model)));
                events
            }
            GeminiEvent::ToolUse {
                tool_name,
                tool_id,
                parameters,
            } => {
                let mut events = self.flush();
                events.extend(events_of(&ClaudeStreamLine::assistant(
                    ClaudeStreamBlock::tool_use(tool_id, tool_name, parameters),
                )));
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
                events.extend(events_of(&ClaudeStreamLine::user(
                    ClaudeStreamBlock::tool_result(tool_id, content, failed),
                )));
                events
            }
            GeminiEvent::Error { severity, message } => {
                let mut events = self.flush();
                let text = format!(
                    "{LOG_PREFIX} {}{MESSAGE_SEPARATOR}{message}",
                    severity.as_str()
                );
                events.push(AgentEvent::Raw(Value::String(text)));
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
                events.extend(events_of(&ClaudeStreamLine::result(
                    reply,
                    failed,
                    stats.as_ref().map(usage_of),
                    stats.map(|stats| stats.duration_ms),
                )));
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
        events.extend(events_of(&ClaudeStreamLine::result(
            message, true, None, None,
        )));
        events
    }
}

#[cfg(test)]
#[path = "../tests/unit/gemini_events_tests.rs"]
mod tests;
