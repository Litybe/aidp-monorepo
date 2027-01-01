use aidp_agents::{models::token_usage::TokenUsage, AgentEvent};
use aidp_provider_stdio::TurnTranslator;
use serde_json::{json, Value};

use crate::models::AntigravityTranslator;

const SUCCESS: &str = include_str!("../fixtures/antigravity/success.jsonl");
const TOOL_ERROR: &str = include_str!("../fixtures/antigravity/tool_error.jsonl");
const RESULT_ERROR: &str = include_str!("../fixtures/antigravity/result_error.jsonl");
const PONG: &str = include_str!("../fixtures/antigravity/pong.jsonl");
const SESSION_ID: &str = "716833ae-b39c-400d-a19e-0272241e010f";
const MODEL: &str = "gemini-helium-low";
const NOT_JSON: &str = "agy printed a banner";
const STDERR: &str = "  boom\n";
const EXIT_CODE_ONE: i32 = 1;
const EXIT_CODE_ARGUMENTS: i32 = 2;
const EXIT_CODE_CANCELLED: i32 = 130;

fn events_of(source: &str) -> Vec<AgentEvent> {
    let mut translator = AntigravityTranslator::default();
    source
        .lines()
        .flat_map(|line| translator.translate(line))
        .collect()
}

fn turn_end(events: &[AgentEvent]) -> (bool, String) {
    match events.last() {
        Some(AgentEvent::TurnEnded {
            is_error, result, ..
        }) => (*is_error, result.clone()),
        other => panic!("expected a turn end, got {other:?}"),
    }
}

/// A run becomes neutral events: session, tool call and result, merged text, then the turn end.
#[test]
fn a_run_becomes_neutral_events() {
    let events = events_of(SUCCESS);
    assert_eq!(
        events[..4],
        [
            AgentEvent::SessionStarted {
                provider_session_id: Some(SESSION_ID.to_string()),
                model: Some(MODEL.to_string()),
                permission_mode: None,
                tools: Value::Null,
            },
            AgentEvent::ToolUse {
                id: "step-2".to_string(),
                name: "run_command".to_string(),
                input: json!({"CommandLine": "echo agytest > cmd.txt"}),
            },
            AgentEvent::ToolResult {
                id: "step-2".to_string(),
                output: Value::String(
                    "Created At: 2026-12-02T17:15:18+01:00\nCompleted At: 2026-12-02T17:15:21+01:00\nCommand exited with code 0.\n\nNo output from the command.".to_string()
                ),
                is_error: false,
            },
            AgentEvent::Text {
                text: "done\n".to_string()
            },
        ]
    );
    let AgentEvent::TurnEnded {
        is_error,
        subtype,
        result,
        usage,
        ..
    } = &events[4]
    else {
        panic!("expected a turn end: {:?}", events[4]);
    };
    assert!(!is_error);
    assert_eq!(subtype.as_deref(), Some("success"));
    assert_eq!(result, "done\n");
    assert_eq!(
        *usage,
        Some(TokenUsage {
            input: 13292,
            output: 99,
            cache_creation: 0,
            cache_read: 9016
        })
    );
    assert_eq!(events.len(), 5);
}

/// A byte order mark before the first line, as a redirected Windows console writes it, is ignored.
#[test]
fn a_leading_byte_order_mark_is_ignored() {
    let events = events_of(PONG);
    assert!(matches!(events[0], AgentEvent::SessionStarted { .. }));
    assert_eq!(turn_end(&events), (false, "pong\n".to_string()));
}

/// A denied or failed tool step is a failed tool result carrying the error message.
#[test]
fn a_failed_tool_step_is_flagged() {
    let events = events_of(TOOL_ERROR);
    let failed = events
        .iter()
        .find_map(|event| match event {
            AgentEvent::ToolResult {
                output, is_error, ..
            } => Some((output.as_str().unwrap_or_default().to_string(), *is_error)),
            _ => None,
        })
        .expect("a tool result");
    assert!(failed.1);
    assert!(failed.0.contains("user denied permission"), "{}", failed.0);
}

/// A result whose status is not `SUCCESS` is a failed turn carrying the error text.
#[test]
fn an_error_result_is_a_failed_turn() {
    let events = events_of(RESULT_ERROR);
    let (failed, message) = turn_end(&events);
    assert!(failed);
    assert!(message.starts_with("invalid model selection"), "{message}");
    assert_eq!(events.len(), 1);
}

/// A line that is not JSON is a log line; a JSON event of an unknown type is kept raw.
#[test]
fn a_line_that_is_not_json_is_a_log_line_and_an_unknown_event_is_raw() {
    let mut translator = AntigravityTranslator::default();
    assert_eq!(
        translator.translate(NOT_JSON),
        [AgentEvent::Log {
            line: NOT_JSON.to_string()
        }]
    );
    let unknown = json!({"event": "mystery", "value": 1});
    assert_eq!(
        translator.translate(&unknown.to_string()),
        [AgentEvent::Raw(unknown)]
    );
}

/// The echo of the user's prompt and steps of other types are dropped.
#[test]
fn the_user_echo_and_other_steps_are_dropped() {
    let mut translator = AntigravityTranslator::default();
    let echo = r#"{"event":"step_update","step_update":{"step_index":0,"state":"DONE","step_type":"user_input"}}"#;
    let other = r#"{"event":"step_update","step_update":{"step_index":1,"state":"DONE","step_type":"error_message"}}"#;
    assert!(translator.translate(echo).is_empty());
    assert!(translator.translate(other).is_empty());
}

fn failure_message(code: Option<i32>, stderr: &str) -> String {
    let mut translator = AntigravityTranslator::default();
    let events = translator.finish(code, false, stderr);
    assert!(translator.failed());
    let (failed, message) = turn_end(&events);
    assert!(failed);
    message
}

/// Exit 2 is an argument error, reported with the stderr tail.
#[test]
fn exit_2_reports_the_refused_arguments() {
    let message = failure_message(Some(EXIT_CODE_ARGUMENTS), STDERR);
    assert!(message.contains("refused its arguments") && message.ends_with("boom"));
}

/// Another failure reports its code and stderr; a missing code is reported too.
#[test]
fn another_failure_reports_its_code_and_stderr() {
    assert_eq!(
        failure_message(Some(EXIT_CODE_ONE), STDERR),
        "Antigravity CLI exited with code 1: boom"
    );
    assert!(failure_message(None, "").contains("without an exit code"));
}

/// A clean exit with no result is a failed turn, never a silent success.
#[test]
fn a_clean_exit_without_a_result_fails() {
    assert_eq!(
        failure_message(Some(0), ""),
        "Antigravity CLI ended without a result"
    );
}

/// A reported result, a cancel and a failed result add no failure of their own.
#[test]
fn reported_and_cancelled_runs_add_no_failure() {
    let mut reported = AntigravityTranslator::default();
    for line in PONG.lines() {
        reported.translate(line);
    }
    assert!(reported.finish(Some(0), false, "").is_empty());
    let mut cancelled = AntigravityTranslator::default();
    assert!(cancelled
        .finish(Some(EXIT_CODE_CANCELLED), true, "")
        .is_empty());
    assert!(!cancelled.failed());
    let mut failed = AntigravityTranslator::default();
    for line in RESULT_ERROR.lines() {
        failed.translate(line);
    }
    assert!(failed.finish(Some(EXIT_CODE_ONE), false, STDERR).is_empty());
}

/// Pending text is flushed before the turn the host cut off.
#[test]
fn pending_text_is_flushed_at_the_end() {
    let mut translator = AntigravityTranslator::default();
    translator.translate(
        r#"{"event":"step_update","step_update":{"step_index":1,"state":"ACTIVE","step_type":"agent_response","text_delta":"half"}}"#,
    );
    let events = translator.abort("stopped");
    assert_eq!(
        events[0],
        AgentEvent::Text {
            text: "half".to_string()
        }
    );
    assert_eq!(turn_end(&events), (true, "stopped".to_string()));
}

fn step_line(index: u64, state: &str, kind: &str, extra: &str) -> String {
    format!(
        r#"{{"event":"step_update","step_update":{{"step_index":{index},"state":"{state}","step_type":"{kind}"{extra}}}}}"#
    )
}

fn texts(events: &[AgentEvent]) -> Vec<&str> {
    events
        .iter()
        .filter_map(|event| match event {
            AgentEvent::Text { text } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

/// Whitespace-only text is never an event, the kept reply has no trailing whitespace, and a new
/// `agent_response` step never merges into the previous one.
#[test]
fn text_steps_do_not_merge_and_blank_text_is_dropped() {
    let mut translator = AntigravityTranslator::default();
    let mut events = Vec::new();
    for line in [
        step_line(1, "DONE", "agent_response", r#","text_delta":"\n""#),
        step_line(3, "ACTIVE", "agent_response", r#","text_delta":"one""#),
        step_line(3, "DONE", "agent_response", r#","text_delta":"\n""#),
        step_line(5, "ACTIVE", "agent_response", r#","text_delta":"two""#),
    ] {
        events.extend(translator.translate(&line));
    }
    events.extend(translator.abort("stop"));
    assert_eq!(texts(&events), ["one\n", "two"]);
    assert_eq!(translator.reply.last_reply, "two");
}

/// A tool call is reported once per step, named from `tool_info` when the step has no name, and a
/// result with no earlier `ACTIVE` starts the call first.
#[test]
fn tool_calls_are_reported_once_and_started_before_their_result() {
    let mut translator = AntigravityTranslator::default();
    let info = r#","tool_info":{"name":"run_command","parameters":{"a":1}}"#;
    let mut events = Vec::new();
    for line in [
        step_line(2, "ACTIVE", "tool", info),
        step_line(2, "ACTIVE", "tool", info),
        step_line(2, "DONE", "tool", info),
        step_line(4, "ERROR", "tool", r#","tool_name":"write_file""#),
    ] {
        events.extend(translator.translate(&line));
    }
    let shape: Vec<(&str, String)> = events
        .iter()
        .map(|event| match event {
            AgentEvent::ToolUse { id, name, .. } => ("use", format!("{id} {name}")),
            AgentEvent::ToolResult { id, is_error, .. } => ("result", format!("{id} {is_error}")),
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(
        shape,
        [
            ("use", "step-2 run_command".to_string()),
            ("result", "step-2 false".to_string()),
            ("use", "step-4 write_file".to_string()),
            ("result", "step-4 true".to_string()),
        ]
    );
}

/// A result with no `duration_seconds` reports no duration.
#[test]
fn a_result_without_a_duration_reports_none() {
    let mut translator = AntigravityTranslator::default();
    let events = translator.translate(r#"{"event":"result","result":{"status":"SUCCESS"}}"#);
    assert!(matches!(
        events[0],
        AgentEvent::TurnEnded {
            duration_ms: None,
            ..
        }
    ));
}
