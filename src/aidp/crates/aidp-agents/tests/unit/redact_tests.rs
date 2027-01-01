use crate::models::mcp_configuration::McpConfiguration;
use crate::redact::mcp_secret_values;
use std::collections::BTreeMap;

use super::{redact_event, redact_text, secret_values};
use crate::models::agent_task::AgentTask;
use crate::models::enums::agent_event::AgentEvent;
use crate::models::enums::agent_task_status::AgentTaskStatus;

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

const MCP_SECRET: &str = "confidential-fixture-value";
const RAW_INIT: &str = include_str!("../fixtures/mcp/raw_init.json");

fn mcp(configuration: serde_json::Value) -> Vec<String> {
    let configuration: McpConfiguration =
        serde_json::from_value(configuration).expect("configuration");
    mcp_secret_values(Some(&configuration))
}

#[test]
fn a_secret_quoted_in_a_task_subject_is_masked() {
    let event = AgentEvent::TasksChanged {
        tasks: vec![AgentTask {
            id: "1".to_string(),
            subject: format!("rotate {SECRET}"),
            status: AgentTaskStatus::Pending,
        }],
    };
    let AgentEvent::TasksChanged { tasks } = redact_event(&secret_values(&env()), event) else {
        panic!("tasks stay tasks");
    };
    assert_eq!(tasks[0].subject, "rotate <redacted>");
}

#[test]
fn flags_and_commands_of_a_server_are_not_secrets() {
    let found = mcp(serde_json::json!({
        "servers": [{"name": "local", "transport": "stdio", "command": "npx",
                     "args": ["-y", "@scope/server-name"], "env": {"DEBUG": "1"}}]
    }));
    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn credentials_written_in_the_arguments_of_a_server_are_secrets() {
    let key_file = std::env::temp_dir().join("key.pem").display().to_string();
    let mut found = mcp(serde_json::json!({
        "servers": [{"name": "local", "transport": "stdio", "command": "npx", "args": [
            "-y", "@scope/server-name",
            "--api-key", "flag-value-1",
            "--token=joined-value-2",
            "-e", "GITHUB_PAT=variable-value-3",
            "--header", "Authorization: Bearer header-value-4",
            "https://h.test/mcp?key=query-value-5",
            "--auth", "--transport-http",
            "--key-file", key_file,
            "--project", "readable-name"
        ]}]
    }));
    found.sort();
    assert_eq!(
        found,
        [
            "flag-value-1",
            "header-value-4",
            "joined-value-2",
            "query-value-5",
            "variable-value-3"
        ]
    );
}

#[test]
fn placeholders_decoded_parameters_and_url_passwords_are_secrets() {
    let mut found = mcp(serde_json::json!({
        "servers": [{"name": "web", "transport": "http",
                     "url": "https://user:password-123@h.test/?token=literal%2Dquery-value#part",
                     "headers": {"Authorization": "Bearer ${TOKEN}"}}],
        "environment": {"TOKEN": MCP_SECRET}
    }));
    found.sort();
    assert_eq!(
        found,
        [
            MCP_SECRET,
            "literal%2Dquery-value",
            "literal-query-value",
            "password-123"
        ]
    );
}

#[test]
fn a_raw_protocol_message_keeps_its_control_fields() {
    let secrets = [MCP_SECRET.to_string(), "confidential".to_string()];
    let event = AgentEvent::Raw(serde_json::from_str(RAW_INIT).expect("fixture"));
    let AgentEvent::Raw(message) = redact_event(&secrets, event) else {
        panic!("raw stays raw");
    };
    assert_eq!(message["session_id"], MCP_SECRET);
    assert_eq!(message["message"]["content"][0]["text"], "init <redacted>");
}

#[test]
fn absolute_paths_are_not_masked_as_secrets() {
    let home = std::env::temp_dir().join("home").display().to_string();
    let found = mcp(serde_json::json!({
        "servers": [{"name": "local", "transport": "stdio", "command": "npx", "args": ["${HOME}"]}],
        "environment": {"HOME": home}
    }));
    assert!(found.is_empty(), "{found:?}");
}
