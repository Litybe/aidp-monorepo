use super::*;
use serde_json::json;
use std::collections::BTreeMap;

const LINES: &str = include_str!("../fixtures/claude_events/lines.json");
const INIT: &str = "init";
const NOTICE: &str = "notice";
const COMPACT: &str = "compact";
const ASSISTANT: &str = "assistant";
const SUBAGENT: &str = "subagent";
const NO_USAGE: &str = "no_usage";
const QUESTION: &str = "question";
const QUESTION_WITHOUT_INPUT: &str = "question_without_input";
const WORKFLOW: &str = "workflow";
const USER: &str = "user";
const RESULT: &str = "result";
const RESULT_BARE: &str = "result_bare";
const RATE_LIMIT: &str = "rate_limit";
const RATE_LIMIT_EMPTY: &str = "rate_limit_empty";
const RATE_LIMIT_MISSING: &str = "rate_limit_missing";
const PERMISSION: &str = "permission";
const QUESTION_PERMISSION: &str = "question_permission";
const OTHER_REQUEST: &str = "other_request";
const RESPONSE: &str = "response";
const UNKNOWN: &str = "unknown";
const SECRET_LINE: &str = "secret";
const SECRET_VALUE: &str = "hunter2";
const SECRET_NAME: &str = "TOKEN";
const NOT_JSON: &str = "warning: not json";
const DEFAULT_SUBTYPE: &str = "info";
const COMPACT_SUBTYPE: &str = "compact_boundary";

fn message(name: &str) -> Value {
    serde_json::from_str::<Value>(LINES).unwrap()[name].clone()
}

fn events(name: &str) -> Vec<AgentEvent> {
    claude_line_events(&message(name).to_string(), None)
}

#[test]
fn init_becomes_a_started_session() {
    assert_eq!(
        events(INIT),
        vec![AgentEvent::SessionStarted(SessionInfo {
            session_id: Some("s-1".to_string()),
            model: Some("claude-sonnet-5".to_string()),
            permission_mode: Some("plan".to_string()),
            tools: json!(["Bash"]),
        })]
    );
}

#[test]
fn other_system_lines_become_notices_and_compaction_adds_its_event() {
    let notice = events(NOTICE);
    assert!(matches!(
        &notice[..],
        [AgentEvent::SessionNotice { subtype, info }]
            if subtype == DEFAULT_SUBTYPE && info.tools.is_null()
    ));
    let compact = events(COMPACT);
    assert!(matches!(
        &compact[..],
        [AgentEvent::SessionNotice { subtype, .. }, AgentEvent::ContextCompacted]
            if subtype == COMPACT_SUBTYPE
    ));
}

#[test]
fn assistant_message_yields_its_context_then_its_blocks_then_its_end() {
    assert_eq!(
        events(ASSISTANT),
        vec![
            AgentEvent::ContextUsage(ContextReading {
                tokens: 60,
                model: Some("claude-opus-4[1m]".to_string()),
            }),
            AgentEvent::Thinking {
                text: "hmm".to_string()
            },
            AgentEvent::Text {
                text: "hello".to_string()
            },
            AgentEvent::ToolUse {
                id: "t-1".to_string(),
                name: "Read".to_string(),
                input: json!({"path": "a"}),
            },
            AgentEvent::MessageEnd,
        ]
    );
}

#[test]
fn sub_agent_and_usage_less_messages_report_no_context() {
    assert!(!events(SUBAGENT)
        .iter()
        .any(|event| matches!(event, AgentEvent::ContextUsage(_))));
    assert_eq!(events(NO_USAGE), vec![AgentEvent::MessageEnd]);
}

#[test]
fn the_question_tool_becomes_a_question_and_the_workflow_tool_a_driver_signal() {
    assert_eq!(
        events(QUESTION),
        vec![
            AgentEvent::Question {
                id: "q-1".to_string(),
                questions: json!([{"question": "Which?"}]),
            },
            AgentEvent::MessageEnd,
        ]
    );
    assert_eq!(
        events(QUESTION_WITHOUT_INPUT)[0],
        AgentEvent::Question {
            id: "q-2".to_string(),
            questions: json!([]),
        }
    );
    assert_eq!(
        events(WORKFLOW)[..2],
        [
            AgentEvent::WorkflowToolUse {
                id: "w-1".to_string()
            },
            AgentEvent::ToolUse {
                id: "w-1".to_string(),
                name: "Workflow".to_string(),
                input: json!({"scriptPath": "w.js"}),
            },
        ]
    );
}

#[test]
fn tool_results_keep_their_output_and_error_flag() {
    assert_eq!(
        events(USER),
        vec![
            AgentEvent::ToolResult {
                id: "t-1".to_string(),
                output: json!("body"),
                is_error: true,
            },
            AgentEvent::ToolResult {
                id: "t-2".to_string(),
                output: Value::Null,
                is_error: false,
            },
        ]
    );
}

#[test]
fn a_result_reports_its_usage_then_the_turn_end() {
    assert_eq!(
        events(RESULT),
        vec![
            AgentEvent::Usage(TokenUsage {
                input: 1,
                output: 2,
                cache_creation: 3,
                cache_read: 4,
            }),
            AgentEvent::TurnEnd(TurnReport {
                is_error: false,
                text: "done".to_string(),
                outcome: Some("success".to_string()),
                cost_usd: Some(0.5),
                duration_ms: Some(12),
            }),
        ]
    );
    assert_eq!(
        events(RESULT_BARE),
        vec![AgentEvent::TurnEnd(TurnReport {
            is_error: false,
            text: String::new(),
            outcome: None,
            cost_usd: None,
            duration_ms: None,
        })]
    );
}

#[test]
fn rate_limit_lines_become_quota_updates() {
    assert_eq!(
        events(RATE_LIMIT),
        vec![AgentEvent::RateLimit(QuotaUpdate {
            status: "allowed_warning".to_string(),
            is_using_overage: true,
            short_window: Some(QuotaWindow {
                utilization: 0.5,
                resets_at: 100
            }),
            long_window: Some(QuotaWindow {
                utilization: 0.25,
                resets_at: 0
            }),
        })]
    );
    assert!(matches!(
        &events(RATE_LIMIT_EMPTY)[..],
        [AgentEvent::RateLimit(update)]
            if update.status == UNKNOWN_RATE_LIMIT_STATUS && update.short_window.is_none()
    ));
    assert!(events(RATE_LIMIT_MISSING).is_empty());
}

#[test]
fn control_requests_keep_their_raw_line_before_their_request() {
    let permission = events(PERMISSION);
    assert_eq!(permission[0], AgentEvent::Raw(message(PERMISSION)));
    assert_eq!(
        permission[1],
        AgentEvent::PermissionRequest {
            id: "p-1".to_string(),
            tool: "Bash".to_string(),
            input: json!({"command": "ls"}),
        }
    );
    let question = events(QUESTION_PERMISSION);
    assert_eq!(
        question[1],
        AgentEvent::QuestionPermission {
            id: "p-2".to_string(),
            questions: json!([{"question": "Which?"}]),
        }
    );
    assert_eq!(
        events(OTHER_REQUEST),
        vec![AgentEvent::Raw(message(OTHER_REQUEST))]
    );
}

#[test]
fn lines_without_a_typed_counterpart_stay_raw_and_text_that_is_not_json_is_logged() {
    for name in [RESPONSE, UNKNOWN] {
        assert_eq!(events(name), vec![AgentEvent::Raw(message(name))]);
    }
    assert_eq!(
        claude_line_events(NOT_JSON, None),
        vec![AgentEvent::Log {
            text: NOT_JSON.to_string()
        }]
    );
}

#[test]
fn configured_secrets_are_redacted_before_the_events_are_built() {
    let configuration = McpConfiguration {
        environment: BTreeMap::from([(SECRET_NAME.to_string(), SECRET_VALUE.to_string())]),
        servers: Vec::new(),
    };
    let translated = claude_line_events(&message(SECRET_LINE).to_string(), Some(&configuration));
    let text = format!("{translated:?}");
    assert!(!text.contains(SECRET_VALUE), "leaked in {text}");
    let log = claude_line_events(&format!("{NOT_JSON} {SECRET_VALUE}"), Some(&configuration));
    assert!(!format!("{log:?}").contains(SECRET_VALUE));
}
