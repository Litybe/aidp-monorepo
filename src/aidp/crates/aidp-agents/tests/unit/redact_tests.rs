use crate::redact::mcp_secret_values;
use crate::McpConfiguration;
use std::collections::BTreeMap;

use super::{redact_event, redact_text, secret_values};
use crate::models::enums::agent_event::AgentEvent;

const SECRET: &str = "sk-live-0123456789";
const FLAG: &str = "true";

fn env() -> BTreeMap<String, String> {
    BTreeMap::from([
        ("API_KEY".to_string(), SECRET.to_string()),
        ("USE_FLAG".to_string(), FLAG.to_string()),
    ])
}

/// New: only values long enough to be credentials are secrets; flags are kept readable.
#[test]
fn flags_are_not_secrets() {
    assert_eq!(secret_values(&env()), [SECRET]);
}

/// New: every occurrence of a secret is masked in text and in nested tool payloads.
#[test]
fn events_lose_their_secrets() {
    let secrets = secret_values(&env());
    assert_eq!(
        redact_text(&secrets, &format!("key {SECRET} and {SECRET}")),
        "key <redacted> and <redacted>"
    );
    let event = AgentEvent::ToolResult {
        id: "t".to_string(),
        output: serde_json::json!({ "out": [format!("x{SECRET}")] }),
        is_error: false,
    };
    let AgentEvent::ToolResult { output, .. } = redact_event(&secrets, event) else {
        panic!("a tool result stays a tool result");
    };
    assert_eq!(output, serde_json::json!({ "out": ["x<redacted>"] }));
    let log = redact_event(
        &secrets,
        AgentEvent::Log {
            line: format!("{FLAG} {SECRET}"),
        },
    );
    assert_eq!(
        log,
        AgentEvent::Log {
            line: "true <redacted>".to_string()
        }
    );
}

/// New: a sub-agent's nested event is masked like a top-level one.
#[test]
fn nested_events_lose_their_secrets() {
    let secrets = secret_values(&env());
    let event = AgentEvent::Nested {
        parent_tool_use_id: "p".to_string(),
        event: Box::new(AgentEvent::Text {
            text: format!("k {SECRET}"),
        }),
    };
    let AgentEvent::Nested { event, .. } = redact_event(&secrets, event) else {
        panic!("a nested event stays nested");
    };
    assert_eq!(
        *event,
        AgentEvent::Text {
            text: "k <redacted>".to_string()
        }
    );
}

#[test]
fn the_credentials_of_mcp_servers_are_found_and_paths_are_not() {
    let folder = std::env::temp_dir().to_string_lossy().into_owned();
    let configuration: McpConfiguration = serde_json::from_value(serde_json::json!({
        "servers": [
            {"name": "web", "transport": "http", "url": "https://h.test/mcp?key=url-secret-1", "headers": {"Authorization": "Bearer header-secret-1"}},
            {"name": "local", "transport": "stdio", "command": "node", "env": {"KEY": "env-secret-123", "ROOT": folder}}
        ]
    }))
    .expect("configuration");

    let mut found = mcp_secret_values(Some(&configuration));
    found.sort();

    assert_eq!(found, ["env-secret-123", "header-secret-1", "url-secret-1"]);
    assert!(mcp_secret_values(None).is_empty());
}
