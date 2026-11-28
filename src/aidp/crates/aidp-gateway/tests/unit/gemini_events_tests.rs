use aidp_agents::{AgentEvent, SessionInfo, TokenUsage, TurnReport};
use serde_json::{json, Value};

use crate::models::gemini_translator::GeminiTranslator;

const SUCCESS: &str = include_str!("../fixtures/gemini/success.jsonl");
const TOOL_ERROR: &str = include_str!("../fixtures/gemini/tool_error.jsonl");
const RESULT_ERROR: &str = include_str!("../fixtures/gemini/result_error.jsonl");
const SESSION_ID: &str = "6f1d1b52-0f34-4c63-9a57-1d2a3c4b5e60";
const NOT_JSON: &str = "gemini printed a banner";
const STDERR: &str = "  quota banner\n";
const EXIT_CODE_ONE: i32 = 1;
const EXIT_CODE_AUTHENTICATION: i32 = 41;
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

/// A whole run becomes neutral events, with the chunks of one reply merged into one text.
#[test]
fn a_run_becomes_typed_events() {
    let events = events_of(SUCCESS);
    assert_eq!(
        events[..9],
        [
            AgentEvent::SessionStarted(SessionInfo {
                session_id: Some(SESSION_ID.to_string()),
                model: Some(MODEL.to_string()),
                permission_mode: None,
                tools: Value::Null,
            }),
            text("I will look first."),
            AgentEvent::MessageEnd,
            AgentEvent::ToolUse {
                id: TOOL_ID.to_string(),
                name: TOOL_NAME.to_string(),
                input: json!({"dir_path": "."}),
            },
            AgentEvent::MessageEnd,
            AgentEvent::ToolResult {
                id: TOOL_ID.to_string(),
                output: json!("README.md"),
                is_error: false,
            },
            AgentEvent::Log {
                text: LOG_WARNING.to_string()
            },
            text("One file: README.md."),
            AgentEvent::MessageEnd,
        ]
    );
}

/// The turn end carries the last reply, the fresh input beside the cached one, and the duration.
#[test]
fn the_result_carries_the_reply_and_the_usage() {
    let events = events_of(SUCCESS);
    assert_eq!(
        events[9..],
        [
            AgentEvent::Usage(TokenUsage {
                input: 100,
                output: 30,
                cache_creation: 0,
                cache_read: 20,
            }),
            AgentEvent::TurnEnd(TurnReport {
                is_error: false,
                text: "One file: README.md.".to_string(),
                outcome: Some("success".to_string()),
                cost_usd: None,
                duration_ms: Some(4000),
            }),
        ]
    );
}

/// A failed tool result carries the error message and the error flag.
#[test]
fn a_failed_tool_result_is_flagged() {
    let events = events_of(TOOL_ERROR);
    assert!(events.contains(&AgentEvent::ToolResult {
        id: "tool-9".to_string(),
        output: json!("Command failed"),
        is_error: true,
    }));
}

/// A result with status error ends the turn as an error carrying the CLI's message.
#[test]
fn an_error_result_is_a_failed_turn() {
    let events = events_of(RESULT_ERROR);
    let Some(AgentEvent::TurnEnd(report)) = events.last() else {
        panic!("the run must end with a turn end");
    };
    assert!(report.is_error);
    assert_eq!(report.outcome.as_deref(), Some("error"));
    assert_eq!(report.text, "Quota exceeded for this model");
}

/// A line that is not an event is kept as a log line, after the text gathered before it.
#[test]
fn a_line_that_is_not_json_is_a_log_line() {
    let mut translator = GeminiTranslator::default();
    let events = translator.translate(NOT_JSON);
    assert_eq!(
        events,
        vec![AgentEvent::Log {
            text: NOT_JSON.to_string()
        }]
    );
}

fn failure_message(
    code: Option<i32>,
    cancelled: bool,
    stderr: &str,
    source: &str,
) -> Option<String> {
    let mut translator = GeminiTranslator::default();
    for line in source.lines() {
        translator.translate(line);
    }
    translator
        .finish(code, cancelled, stderr)
        .into_iter()
        .find_map(|event| match event {
            AgentEvent::TurnEnd(report) if report.is_error => Some(report.text),
            _ => None,
        })
}

/// Exit 41 reports the missing authentication, whatever stderr said.
#[test]
fn exit_41_reports_the_missing_authentication() {
    let message = failure_message(Some(EXIT_CODE_AUTHENTICATION), false, STDERR, "").unwrap();
    assert!(
        message.starts_with("Gemini CLI is not authenticated"),
        "{message}"
    );
}

/// Another non-zero exit reports its code and the end of stderr.
#[test]
fn another_failure_reports_its_code_and_stderr() {
    let message = failure_message(Some(EXIT_CODE_ONE), false, STDERR, "").unwrap();
    assert_eq!(message, "Gemini CLI exited with code 1: quota banner");
}

/// A clean exit, a cancellation and an error already reported add no failure line.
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

/// An exit that is non-zero after a successful result still fails the run.
#[test]
fn a_non_zero_exit_after_a_success_result_still_fails() {
    let message = failure_message(Some(EXIT_CODE_ONE), false, "", SUCCESS).unwrap();
    assert_eq!(message, "Gemini CLI exited with code 1");
}

/// Text still pending when the process ends is flushed.
#[test]
fn pending_text_is_flushed_at_the_end() {
    let mut translator = GeminiTranslator::default();
    assert!(translator
        .translate(r#"{"type":"message","role":"assistant","content":"tail"}"#)
        .is_empty());
    let events = translator.finish(Some(0), false, "");
    assert!(events.iter().any(|event| matches!(
        event,
        AgentEvent::Text { text } if text == "tail"
    )));
}
