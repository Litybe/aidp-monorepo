//! Masks the values of a provider's resolved environment in what leaves the provider crate.

use std::collections::BTreeMap;
use std::path::Path;

use aidp_util::redaction::{is_secret_name, mask};

use crate::models::constants::redaction::{CONTROL_FIELDS, MIN_SECRET_CHARS, PAYLOAD_FIELDS};
use crate::models::enums::agent_event::AgentEvent;
use crate::models::mcp_configuration::McpConfiguration;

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

/// The credentials `configuration` carries: its variables, headers, URL parameters and password,
/// server environment and named arguments. An absolute path is not one, and the session names it all the time.
pub fn mcp_secret_values(configuration: Option<&McpConfiguration>) -> Vec<String> {
    let Some(held) = configuration else {
        return Vec::new();
    };
    let mut found = Vec::new();
    let expand = |value: &str| held.expand(value).unwrap_or_else(|_| value.to_string());
    let mut environment: Vec<String> = held.environment.values().cloned().collect();
    for server in &held.servers {
        for header in server.headers.values().map(|value| expand(value)) {
            found.push(header_credential(&header));
        }
        if let Some(url) = server.url.as_deref().map(expand) {
            found.extend(url_credentials(&url));
        }
        environment.extend(server.env.values().map(|value| expand(value)));
        let args: Vec<String> = server.args.iter().map(|value| expand(value)).collect();
        environment.extend(argument_credentials(&args));
    }
    found.extend(
        environment
            .into_iter()
            .filter(|value| !Path::new(value).is_absolute()),
    );
    let found = found
        .into_iter()
        .map(|value| (value.clone(), value))
        .collect();
    secret_values(&found)
}

/// A header value without its scheme (`Bearer`).
fn header_credential(header: &str) -> String {
    let header = header.trim();
    let credential = header.split_once(' ').map_or(header, |(_, rest)| rest);
    credential.trim().to_string()
}

/// The values `args` gives to a secret name: `--token x`, `--token=x`, `TOKEN=x`, `Authorization: Bearer x`,
/// and the credentials of their URLs.
fn argument_credentials(args: &[String]) -> Vec<String> {
    let secret = |name: &str| is_secret_name(&name.trim().replace('-', "_"));
    let mut found = Vec::new();
    for (index, arg) in args.iter().enumerate() {
        found.extend(url_credentials(arg));
        if let Some((name, value)) = arg.split_once(['=', ':']) {
            if secret(name) {
                found.push(header_credential(value));
            }
        } else if arg.starts_with('-') && secret(arg) {
            let value = args.get(index + 1).filter(|next| !next.starts_with('-'));
            found.extend(value.cloned());
        }
    }
    found
}

/// The password of `url` and its query values, as written and decoded.
fn url_credentials(url: &str) -> Vec<String> {
    let mut found = Vec::new();
    let password = url
        .split_once("://")
        .and_then(|(_, rest)| rest.split(['/', '?', '#']).next())
        .and_then(|authority| authority.rsplit_once('@'))
        .and_then(|(user, _)| user.split_once(':'));
    if let Some((_, password)) = password {
        found.push(password.to_string());
    }
    if let Some((_, query)) = url.split_once('?') {
        let query = query.split('#').next().unwrap_or_default();
        for (_, value) in query.split('&').filter_map(|pair| pair.split_once('=')) {
            found.push(value.to_string());
            found.push(aidp_util::url::decode_query(value));
        }
    }
    found
}

/// Adds the credentials of each of `configurations` to `secrets`, keeping the longest first.
pub fn add_mcp_secrets<'a>(
    secrets: &mut Vec<String>,
    configurations: impl IntoIterator<Item = Option<&'a McpConfiguration>>,
) {
    for configuration in configurations {
        secrets.extend(mcp_secret_values(configuration));
    }
    secrets.sort_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));
    secrets.dedup();
}

/// `text` with every occurrence of a secret replaced.
pub fn redact_text(secrets: &[String], text: &str) -> String {
    secrets
        .iter()
        .fold(text.to_string(), |redacted, secret| mask(&redacted, secret))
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

/// A raw protocol message: control fields are kept, everything else is masked.
fn redact_protocol(secrets: &[String], value: &mut serde_json::Value) {
    match value {
        serde_json::Value::Object(values) => {
            for (key, value) in values {
                if CONTROL_FIELDS.contains(&key.as_str()) {
                    continue;
                }
                if PAYLOAD_FIELDS.contains(&key.as_str()) {
                    redact_json(secrets, value);
                } else {
                    redact_protocol(secrets, value);
                }
            }
        }
        serde_json::Value::Array(values) => values
            .iter_mut()
            .for_each(|value| redact_protocol(secrets, value)),
        _ => redact_json(secrets, value),
    }
}

/// `event` with every secret masked in its text, log line, result, tasks and tool payloads.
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
        AgentEvent::Raw(value) => redact_protocol(secrets, value),
        AgentEvent::TasksChanged { tasks } => tasks
            .iter_mut()
            .for_each(|task| task.subject = redact_text(secrets, &task.subject)),
        AgentEvent::Nested { event: inner, .. } => {
            **inner = redact_event(
                secrets,
                std::mem::replace(&mut **inner, AgentEvent::Compacted),
            );
        }
        AgentEvent::SessionStarted { .. }
        | AgentEvent::Notice { .. }
        | AgentEvent::Capabilities { .. }
        | AgentEvent::ContextUsage { .. }
        | AgentEvent::Compacted
        | AgentEvent::BackgroundRunStarted { .. }
        | AgentEvent::RateLimit { .. }
        | AgentEvent::Exited { .. } => {}
    }
    event
}

#[cfg(test)]
#[path = "../tests/unit/redact_tests.rs"]
mod tests;
