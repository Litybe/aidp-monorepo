use aidp_agents::{models::token_usage::TokenUsage, AgentEvent};
use aidp_provider_stdio::TurnTranslator;
use serde_json::{json, Value};

use crate::models::HermesTranslator;

const SUCCESS: &str = include_str!("../fixtures/hermes/success.jsonl");
const RESULT_ERROR: &str = include_str!("../fixtures/hermes/result_error.jsonl");
const RESUME_REFUSED: &str = include_str!("../fixtures/hermes/resume_refused.jsonl");
const RESUME: &str = include_str!("../fixtures/hermes/resume.jsonl");
const SESSION_ID: &str = "local-d4d6055510dd62e1e36a28c61e33df679dca0b96ac4486de8b5f12a6b3b0de69";
const DOC_SESSION_ID: &str = "20261204_203015_a1b2c3";
const MODEL: &str = "auto";
const TOOL_CALL_ID: &str = "call_17958858662277601971";
const TOOL_OUTPUT: &str = r#"{"content": "1|pong", "total_lines": 1, "file_size": 6, "truncated": false, "is_binary": false, "is_image": false, "not_found": false}"#;
const NOT_JSON: &str = "hermes printed a banner";
const STDERR: &str = "  boom\n";

fn events_of(source: &str) -> Vec<AgentEvent> {
    let mut translator = HermesTranslator::default();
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

/// A real run becomes neutral events: session without id, paired tool call and result by
/// `tool_call_id`, merged text, the session id announced by the result, turn end with usage.
#[test]
fn a_run_becomes_neutral_events() {
    let events = events_of(SUCCESS);
    let session = |id: Option<&str>| AgentEvent::SessionStarted {
        provider_session_id: id.map(str::to_string),
        model: Some(MODEL.to_string()),
        permission_mode: None,
        tools: Value::Null,
    };
    assert_eq!(
        events[..5],
        [
            session(None),
            AgentEvent::ToolUse {
                id: TOOL_CALL_ID.to_string(),
                name: "read_file".to_string(),
                input: json!({"path": "note.txt"}),
            },
            AgentEvent::ToolResult {
                id: TOOL_CALL_ID.to_string(),
                output: Value::String(TOOL_OUTPUT.to_string()),
                is_error: false,
            },
            AgentEvent::Text {
                text: "\n\nContenu de note.txt :\n\npong".to_string()
            },
            session(Some(SESSION_ID)),
        ]
    );
    let AgentEvent::TurnEnded {
        is_error,
        subtype,
        result,
        usage,
        duration_ms,
        ..
    } = &events[5]
    else {
        panic!("expected a turn end: {:?}", events[5]);
    };
    assert!(!is_error);
    assert_eq!(subtype.as_deref(), Some("success"));
    assert_eq!(result, "Contenu de note.txt :\n\npong");
    assert_eq!(*duration_ms, Some(189_107));
    assert_eq!(
        *usage,
        Some(TokenUsage {
            input: 21_609,
            output: 99,
            cache_creation: 0,
            cache_read: 6912
        })
    );
    assert_eq!(events.len(), 6);
}

/// A failed tool result is flagged; a result carrying an error is a failed turn with its text.
#[test]
fn a_failed_tool_and_an_error_result_are_flagged() {
    let events = events_of(RESULT_ERROR);
    assert!(events
        .iter()
        .any(|event| matches!(event, AgentEvent::ToolResult { is_error: true, .. })));
    assert_eq!(
        turn_end(&events),
        (true, "iteration budget exhausted".to_string())
    );
}

/// A refused resume names the command that discards the crashed session.
#[test]
fn a_refused_resume_tells_how_to_discard_the_session() {
    let (failed, message) = turn_end(&events_of(RESUME_REFUSED));
    assert!(failed);
    assert!(
        message.ends_with(&format!(
            "hermes sessions discard {DOC_SESSION_ID} --yes` to start over"
        )),
        "{message}"
    );
}

/// A line that is not JSON is a log line; a JSON event of an unknown type is kept raw.
#[test]
fn a_line_that_is_not_json_is_a_log_line_and_an_unknown_event_is_raw() {
    let mut translator = HermesTranslator::default();
    assert_eq!(
        translator.translate(NOT_JSON),
        [AgentEvent::Log {
            line: NOT_JSON.to_string()
        }]
    );
    let unknown = json!({"type": "mystery", "value": 1});
    assert_eq!(
        translator.translate(&unknown.to_string()),
        [AgentEvent::Raw(unknown)]
    );
}

/// A tool result pairs with the oldest open call of its name; one with no call starts its own.
#[test]
fn tool_results_pair_by_name_then_order() {
    let mut translator = HermesTranslator::default();
    let mut ids = Vec::new();
    for line in [
        r#"{"type":"tool_use","name":"a"}"#,
        r#"{"type":"tool_use","name":"b"}"#,
        r#"{"type":"tool_result","name":"b","output":"x"}"#,
        r#"{"type":"tool_result","name":"a","output":"y"}"#,
        r#"{"type":"tool_result","name":"c","output":"z"}"#,
    ] {
        for event in translator.translate(line) {
            if let AgentEvent::ToolUse { id, .. } | AgentEvent::ToolResult { id, .. } = event {
                ids.push(id);
            }
        }
    }
    assert_eq!(ids, ["tool-1", "tool-2", "tool-2", "tool-1", "tool-3"]);
}

fn failure_message(code: Option<i32>, stderr: &str) -> String {
    let mut translator = HermesTranslator::default();
    let events = translator.finish(code, false, stderr);
    assert!(translator.failed());
    let (failed, message) = turn_end(&events);
    assert!(failed);
    message
}

/// Exit codes without a result: arguments, refused resume, others, no code, clean exit.
#[test]
fn an_exit_without_a_result_is_a_failed_turn() {
    let message = failure_message(Some(2), STDERR);
    assert!(message.contains("refused its arguments") && message.ends_with("boom"));
    let message = failure_message(Some(3), "");
    assert!(message.contains("hermes sessions discard"), "{message}");
    assert_eq!(
        failure_message(Some(1), STDERR),
        "Hermes CLI exited with code 1: boom"
    );
    assert!(failure_message(None, "").contains("without an exit code"));
    assert_eq!(
        failure_message(Some(0), ""),
        "Hermes CLI ended without a result"
    );
}

/// A reported result and a cancel add no failure of their own.
#[test]
fn reported_and_cancelled_runs_add_no_failure() {
    let mut reported = HermesTranslator::default();
    for line in RESUME.lines() {
        reported.translate(line);
    }
    assert!(reported.succeeded());
    assert!(reported.finish(Some(0), false, "").is_empty());
    let mut cancelled = HermesTranslator::default();
    assert!(cancelled.finish(Some(130), true, "").is_empty());
    assert!(!cancelled.failed());
    let mut failed = HermesTranslator::default();
    for line in RESULT_ERROR.lines() {
        failed.translate(line);
    }
    assert!(failed.finish(Some(1), false, STDERR).is_empty());
}

/// Pending text is flushed before the turn the host cut off, and an interrupt is not a failure.
#[test]
fn pending_text_is_flushed_at_the_end() {
    let mut translator = HermesTranslator::default();
    translator.translate(r#"{"type":"text","text":"half"}"#);
    let events = translator.abort("stopped");
    assert_eq!(
        events[0],
        AgentEvent::Text {
            text: "half".to_string()
        }
    );
    assert_eq!(turn_end(&events), (true, "stopped".to_string()));
    let mut interrupted = HermesTranslator::default();
    assert_eq!(
        turn_end(&interrupted.interrupted()),
        (false, "[interrupted by user]".to_string())
    );
}

/// An empty result text falls back to the streamed reply.
#[test]
fn an_empty_result_text_keeps_the_streamed_reply() {
    let mut translator = HermesTranslator::default();
    translator.translate(r#"{"type":"text","text":"hi"}"#);
    let events = translator.translate(r#"{"type":"result","exit_code":0,"text":""}"#);
    assert_eq!(turn_end(&events), (false, "hi".to_string()));
}
