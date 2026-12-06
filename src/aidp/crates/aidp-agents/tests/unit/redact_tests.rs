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
