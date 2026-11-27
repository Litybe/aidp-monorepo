use aidp_agents::AgentEvent;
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

fn raw_lines(source: &str) -> Vec<Value> {
    let mut translator = GeminiTranslator::default();
    source
        .lines()
        .flat_map(|line| translator.translate(line))
        .filter_map(|event| match event {
            AgentEvent::Raw(value) => Some(value),
            _ => None,
        })
        .collect()
}

/// A whole run becomes the lines claude would stream, with the chunks of one reply merged.
#[test]
fn a_run_becomes_claude_shaped_lines() {
    let lines = raw_lines(SUCCESS);
    let types: Vec<&str> = lines
        .iter()
        .map(|line| line["type"].as_str().unwrap_or("log"))
        .collect();
    assert_eq!(
        types,
        [
            "system",
            "assistant",
            "assistant",
            "user",
            "log",
            "assistant",
            "result"
        ]
    );
    assert_eq!(lines[0]["subtype"], "init");
    assert_eq!(lines[0]["session_id"], SESSION_ID);
    assert_eq!(lines[0]["model"], "gemini-3-pro");
    assert_eq!(
        lines[1]["message"]["content"][0],
        json!({"type": "text", "text": "I will look first."})
    );
    assert_eq!(
        lines[2]["message"]["content"][0],
        json!({"type": "tool_use", "id": "tool-1", "name": "list_directory", "input": {"dir_path": "."}})
    );
    assert_eq!(
        lines[3]["message"]["content"][0],
        json!({"type": "tool_result", "tool_use_id": "tool-1", "content": "README.md", "is_error": false})
    );
    assert_eq!(lines[4], json!("gemini warning: Loop detected, continuing"));
    assert_eq!(
        lines[5]["message"]["content"][0]["text"],
        "One file: README.md."
    );
}

/// The result carries the last reply, the fresh input beside the cached one, and the duration.
#[test]
fn the_result_carries_the_reply_and_the_usage() {
    let lines = raw_lines(SUCCESS);
    let result = lines.last().unwrap();
    assert_eq!(result["subtype"], "success");
    assert_eq!(result["is_error"], false);
    assert_eq!(result["result"], "One file: README.md.");
    assert_eq!(result["duration_ms"], 4000);
    assert_eq!(
        result["usage"],
        json!({
            "input_tokens": 100,
            "output_tokens": 30,
            "cache_read_input_tokens": 20,
            "cache_creation_input_tokens": 0
        })
    );
}

/// The normalized events follow each raw line, so the contract's own consumers see them too.
#[test]
fn normalized_events_follow_the_raw_line() {
    let mut translator = GeminiTranslator::default();
    let events: Vec<AgentEvent> = SUCCESS
        .lines()
        .flat_map(|line| translator.translate(line))
        .collect();
    assert!(events.iter().any(|event| matches!(
        event,
        AgentEvent::ToolUse { name, .. } if name == "list_directory"
    )));
    assert!(events.iter().any(|event| matches!(
        event,
        AgentEvent::Usage(usage) if usage.input == 100 && usage.cache_read == 20
    )));
}

/// A failed tool result carries the error message and the error flag.
#[test]
fn a_failed_tool_result_is_flagged() {
    let lines = raw_lines(TOOL_ERROR);
    assert_eq!(
        lines[1]["message"]["content"][0],
        json!({"type": "tool_result", "tool_use_id": "tool-9", "content": "Command failed", "is_error": true})
    );
}

/// A result with status error ends the turn as an error carrying the CLI's message.
#[test]
fn an_error_result_is_a_failed_turn() {
    let lines = raw_lines(RESULT_ERROR);
    let result = lines.last().unwrap();
    assert_eq!(result["subtype"], "error");
    assert_eq!(result["is_error"], true);
    assert_eq!(result["result"], "Quota exceeded for this model");
}

/// A line that is not an event is kept as a log string, after the text gathered before it.
#[test]
fn a_line_that_is_not_json_is_a_log_line() {
    let mut translator = GeminiTranslator::default();
    let events = translator.translate(NOT_JSON);
    assert_eq!(
        events,
        vec![AgentEvent::Raw(Value::String(NOT_JSON.to_string()))]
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
            AgentEvent::Raw(value) if value["is_error"] == true => {
                value["result"].as_str().map(str::to_string)
            }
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
