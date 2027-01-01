use aidp_agents::{models::token_usage::TokenUsage, AgentEvent};
use aidp_provider_stdio::TurnTranslator;
use serde_json::{json, Value};

use crate::models::GeminiTranslator;

const SUCCESS: &str = include_str!("../fixtures/gemini/success.jsonl");
const TOOL_ERROR: &str = include_str!("../fixtures/gemini/tool_error.jsonl");
const RESULT_ERROR: &str = include_str!("../fixtures/gemini/result_error.jsonl");
const SESSION_ID: &str = "6f1d1b52-0f34-4c63-9a57-1d2a3c4b5e60";
const NOT_JSON: &str = "gemini printed a banner";
const STDERR: &str = "  quota banner\n";
const EXIT_CODE_ONE: i32 = 1;
const EXIT_CODE_AUTHENTICATION: i32 = 41;
const EXIT_CODE_UNTRUSTED: i32 = 55;
const EXIT_CODE_CANCELLED: i32 = 130;
const MODEL: &str = "gemini-3-pro";
const TOOL_ID: &str = "tool-1";
const TOOL_NAME: &str = "list_directory";
const LOG_WARNING: &str = "gemini warning: Loop detected, continuing";

fn events_of(source: &str) -> Vec<AgentEvent> {
    let mut translator = GeminiTranslator::default();
    source
        .lines()
        .flat_map(|line| translator.translate(line))
        .collect()
}

fn text(content: &str) -> AgentEvent {
    AgentEvent::Text {
        text: content.to_string(),
    }
}

/// Port of THEIRS `a_run_becomes_typed_events`: chunks of one reply merge, onto OURS' variants.
#[test]
fn a_run_becomes_neutral_events() {
    let events = events_of(SUCCESS);
    assert_eq!(
        events[..7],
        [
            AgentEvent::SessionStarted {
                provider_session_id: Some(SESSION_ID.to_string()),
                model: Some(MODEL.to_string()),
                permission_mode: None,
                tools: Value::Null,
            },
            text("I will look first."),
            AgentEvent::ToolUse {
                id: TOOL_ID.to_string(),
                name: TOOL_NAME.to_string(),
                input: json!({"dir_path": "."}),
            },
            AgentEvent::ToolResult {
                id: TOOL_ID.to_string(),
                output: json!("README.md"),
                is_error: false,
            },
            AgentEvent::Log {
                line: LOG_WARNING.to_string()
            },
            text("One file: README.md."),
            AgentEvent::TurnEnded {
                is_error: false,
                subtype: Some("success".to_string()),
                result: "One file: README.md.".to_string(),
                cost_usd: None,
                usage: Some(TokenUsage {
                    input: 100,
                    output: 30,
                    cache_creation: 0,
                    cache_read: 20,
                }),
                duration_ms: Some(4000),
            },
        ]
    );
    assert_eq!(events.len(), 7);
}

/// Port of THEIRS `a_failed_tool_result_is_flagged`.
#[test]
fn a_failed_tool_result_is_flagged() {
    let events = events_of(TOOL_ERROR);
    assert!(events.contains(&AgentEvent::ToolResult {
        id: "tool-9".to_string(),
        output: json!("Command failed"),
        is_error: true,
    }));
}

/// Port of THEIRS `an_error_result_is_a_failed_turn`.
#[test]
fn an_error_result_is_a_failed_turn() {
    let events = events_of(RESULT_ERROR);
    let Some(AgentEvent::TurnEnded {
        is_error,
        subtype,
        result,
        ..
    }) = events.last()
    else {
        panic!("the run must end with a turn end");
    };
    assert!(is_error);
    assert_eq!(subtype.as_deref(), Some("error"));
    assert_eq!(result, "Quota exceeded for this model");
}

/// Port of THEIRS `a_line_that_is_not_json_is_a_log_line`.
#[test]
fn a_line_that_is_not_json_is_a_log_line() {
    let mut translator = GeminiTranslator::default();
    assert_eq!(
        translator.translate(NOT_JSON),
        vec![AgentEvent::Log {
            line: NOT_JSON.to_string()
        }]
    );
}

/// New: a JSON message of an unknown type is kept as `Raw`, as the Claude normalizer does.
#[test]
fn an_unknown_event_is_kept_raw() {
    let mut translator = GeminiTranslator::default();
    let unknown = json!({"type": "heartbeat", "n": 1});
    assert_eq!(
        translator.translate(&unknown.to_string()),
        vec![AgentEvent::Raw(unknown)]
    );
    let malformed = json!({"type": "tool_use", "tool_name": "x"});
    assert_eq!(
        translator.translate(&malformed.to_string()),
        vec![AgentEvent::Raw(malformed)]
    );
}

/// New: the echo of the user's prompt is dropped, and text pending before a raw event is flushed first.
#[test]
fn the_user_echo_is_dropped_and_pending_text_precedes_a_raw_event() {
    let mut translator = GeminiTranslator::default();
    assert!(translator
        .translate(r#"{"type":"message","role":"user","content":"hi"}"#)
        .is_empty());
    assert!(translator
        .translate(r#"{"type":"message","role":"assistant","content":"a"}"#)
        .is_empty());
    let events = translator.translate(r#"{"type":"heartbeat"}"#);
    assert_eq!(events[0], text("a"));
    assert!(matches!(events[1], AgentEvent::Raw(_)));
}

fn failure_message(
    code: Option<i32>,
    silenced: bool,
    stderr: &str,
    source: &str,
) -> Option<String> {
    let mut translator = GeminiTranslator::default();
    for line in source.lines() {
        translator.translate(line);
    }
    translator
        .finish(code, silenced, stderr)
        .into_iter()
        .find_map(|event| match event {
            AgentEvent::TurnEnded {
                is_error: true,
                result,
                ..
            } => Some(result),
            _ => None,
        })
}

/// Port of THEIRS `exit_41_reports_the_missing_authentication`.
#[test]
fn exit_41_reports_the_missing_authentication() {
    let message = failure_message(Some(EXIT_CODE_AUTHENTICATION), false, STDERR, "").unwrap();
    assert!(
        message.starts_with("Gemini CLI is not authenticated"),
        "{message}"
    );
}

/// New: exit 55 reports the untrusted workspace and the variable that trusts it.
#[test]
fn exit_55_reports_the_untrusted_workspace() {
    let message = failure_message(Some(EXIT_CODE_UNTRUSTED), false, STDERR, "").unwrap();
    assert!(
        message.contains("GEMINI_CLI_TRUST_WORKSPACE=true"),
        "{message}"
    );
}

/// Port of THEIRS `another_failure_reports_its_code_and_stderr`.
#[test]
fn another_failure_reports_its_code_and_stderr() {
    let message = failure_message(Some(EXIT_CODE_ONE), false, STDERR, "").unwrap();
    assert_eq!(message, "Gemini CLI exited with code 1: quota banner");
}

/// Port of THEIRS `clean_cancelled_and_reported_runs_add_no_failure`.
#[test]
fn clean_cancelled_and_reported_runs_add_no_failure() {
    assert_eq!(failure_message(Some(0), false, "", SUCCESS), None);
    assert_eq!(
        failure_message(Some(EXIT_CODE_CANCELLED), true, "", ""),
        None
    );
    assert_eq!(
        failure_message(Some(EXIT_CODE_ONE), false, STDERR, RESULT_ERROR),
        None
    );
}

/// Port of THEIRS `a_non_zero_exit_after_a_success_result_still_fails`.
#[test]
fn a_non_zero_exit_after_a_success_result_still_fails() {
    let message = failure_message(Some(EXIT_CODE_ONE), false, "", SUCCESS).unwrap();
    assert_eq!(message, "Gemini CLI exited with code 1");
}

/// Port of THEIRS `pending_text_is_flushed_at_the_end`.
#[test]
fn pending_text_is_flushed_at_the_end() {
    let mut translator = GeminiTranslator::default();
    assert!(translator
        .translate(r#"{"type":"message","role":"assistant","content":"tail"}"#)
        .is_empty());
    let events = translator.finish(Some(0), false, "");
    assert!(events
        .iter()
        .any(|event| matches!(event, AgentEvent::Text { text } if text == "tail")));
}

/// New: a clean exit with no result event still ends the turn, successfully, with the last reply,
/// so a host waiting for the turn end (auto-close, delegation) never hangs on a CLI that omits it.
#[test]
fn a_clean_exit_without_a_result_ends_the_turn() {
    let mut translator = GeminiTranslator::default();
    translator.translate(r#"{"type":"message","role":"assistant","content":"done"}"#);
    let events = translator.finish(Some(0), false, "");
    assert_eq!(
        events[1],
        AgentEvent::TurnEnded {
            is_error: false,
            subtype: Some("success".to_string()),
            result: "done".to_string(),
            cost_usd: None,
            usage: None,
            duration_ms: None,
        }
    );
    assert!(!translator.failed());
}

fn ended_without_result(lines: &[&str]) -> Vec<AgentEvent> {
    let mut translator = GeminiTranslator::default();
    for line in lines {
        translator.translate(line);
    }
    translator.finish(Some(0), false, "")
}

fn turn_end(events: &[AgentEvent]) -> (bool, String) {
    events
        .iter()
        .find_map(|event| match event {
            AgentEvent::TurnEnded {
                is_error, result, ..
            } => Some((*is_error, result.clone())),
            _ => None,
        })
        .expect("a turn end")
}

/// New: an exit 0 with no result event after an `error` event of severity error is a failed turn
/// carrying that error's message, even when the assistant had written something.
#[test]
fn a_clean_exit_after_an_error_event_fails_with_its_message() {
    let events = ended_without_result(&[
        r#"{"type":"message","role":"assistant","content":"partial"}"#,
        r#"{"type":"error","severity":"error","message":"model overloaded"}"#,
    ]);
    assert_eq!(turn_end(&events), (true, "model overloaded".to_string()));
}

/// New: an exit 0 with no result, no answer and no tool is a failed turn, not a silent success.
#[test]
fn a_clean_exit_with_nothing_done_fails() {
    let events = ended_without_result(&[]);
    let (failed, message) = turn_end(&events);
    assert!(failed && message.contains("without a result"), "{message}");
}

/// New: a warning, or a tool run with no text, keeps the synthetic success.
#[test]
fn a_warning_or_tool_activity_keeps_the_synthetic_success() {
    let warned = ended_without_result(&[
        r#"{"type":"message","role":"assistant","content":"done"}"#,
        r#"{"type":"error","severity":"warning","message":"loop detected"}"#,
    ]);
    assert_eq!(turn_end(&warned), (false, "done".to_string()));
    let tooled = ended_without_result(&[
        r#"{"type":"tool_use","tool_name":"ls","tool_id":"t1","parameters":{}}"#,
    ]);
    assert!(!turn_end(&tooled).0);
}

/// A byte order mark before a line does not turn it into a log line.
#[test]
fn a_byte_order_mark_is_not_part_of_the_line() {
    let mut translator = GeminiTranslator::default();
    let events = translator.translate("\u{feff}{\"type\":\"heartbeat\"}");
    assert_eq!(
        events,
        [AgentEvent::Raw(serde_json::json!({"type": "heartbeat"}))]
    );
}
