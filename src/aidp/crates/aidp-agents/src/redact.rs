//! Masks the values of a provider's resolved environment in what leaves the provider crate.

use std::collections::BTreeMap;

use crate::models::constants::redaction::{MIN_SECRET_CHARS, REDACTED_VALUE};
use crate::models::enums::agent_event::AgentEvent;

/// The values of `env` long enough to be credentials, longest first.
pub fn secret_values(env: &BTreeMap<String, String>) -> Vec<String> {
    let mut values: Vec<String> = env
        .values()
        .filter(|value| value.chars().count() >= MIN_SECRET_CHARS)
        .cloned()
        .collect();
    values.sort_by_key(|value| std::cmp::Reverse(value.len()));
    values.dedup();
    values
}

/// `text` with every occurrence of a secret replaced.
pub fn redact_text(secrets: &[String], text: &str) -> String {
    secrets.iter().fold(text.to_string(), |redacted, secret| {
        redacted.replace(secret.as_str(), REDACTED_VALUE)
    })
}

fn redact_json(secrets: &[String], value: &mut serde_json::Value) {
    match value {
        serde_json::Value::String(text) => *text = redact_text(secrets, text),
        serde_json::Value::Array(values) => {
            values
                .iter_mut()
                .for_each(|value| redact_json(secrets, value));
        }
        serde_json::Value::Object(values) => {
            values
                .values_mut()
                .for_each(|value| redact_json(secrets, value));
        }
        _ => {}
    }
}

/// `event` with every secret masked in its text, log line, result and tool payloads.
pub fn redact_event(secrets: &[String], mut event: AgentEvent) -> AgentEvent {
    if secrets.is_empty() {
        return event;
    }
    match &mut event {
        AgentEvent::Text { text } | AgentEvent::Thinking { text } => {
            *text = redact_text(secrets, text);
        }
        AgentEvent::Log { line } => *line = redact_text(secrets, line),
        AgentEvent::TurnEnded { result, .. } => *result = redact_text(secrets, result),
        AgentEvent::ToolUse { input, .. } | AgentEvent::PermissionRequest { input, .. } => {
            redact_json(secrets, input);
        }
        AgentEvent::ToolResult { output, .. } => redact_json(secrets, output),
        AgentEvent::Question { questions, .. } | AgentEvent::QuestionRequest { questions, .. } => {
            redact_json(secrets, questions);
        }
        AgentEvent::Raw(value) => redact_json(secrets, value),
        AgentEvent::Nested { event: inner, .. } => {
            **inner = redact_event(
                secrets,
                std::mem::replace(&mut **inner, AgentEvent::Compacted),
            );
        }
        _ => {}
    }
    event
}

#[cfg(test)]
#[path = "../tests/unit/redact_tests.rs"]
mod tests;
