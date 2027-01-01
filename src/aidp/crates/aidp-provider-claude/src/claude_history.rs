//! The past conversation of a Claude Code transcript, as the neutral session-event JSON a live session streams.

use crate::claude_sessions::{clean_prompt, slug_dir, valid_id};
use crate::claude_stream::ClaudeStreamNormalizer;
use aidp_agents::{output_text, AgentError, AgentEvent};
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::Path;

const MAX_EVENTS: usize = 2000;
const NEWLINE: u8 = 0x0A;

fn turn_end() -> Value {
    json!({ "kind": "turn_end", "result": "", "subtype": "success", "isError": false })
}

fn event_json(event: AgentEvent) -> Option<Value> {
    Some(match event {
        AgentEvent::Text { text } => json!({ "kind": "text", "text": text }),
        AgentEvent::Thinking { text } => json!({ "kind": "thinking", "text": text }),
        AgentEvent::ToolUse { id, name, input } => {
            json!({ "kind": "tool_use", "toolUseId": id, "name": name, "input": input })
        }
        AgentEvent::ToolResult {
            id,
            output,
            is_error,
        } => json!({
            "kind": "tool_result",
            "toolUseId": id,
            "content": output_text(&output),
            "isError": is_error,
        }),
        AgentEvent::Question { id, questions } => {
            json!({ "kind": "question", "toolUseId": id, "questions": questions })
        }
        _ => return None,
    })
}

/// The prompt a user line carries, harness tags removed; `None` for tool results and empty prompts.
fn prompt_text(line: &Value) -> Option<String> {
    let content = &line["message"]["content"];
    let raw = match content {
        Value::String(text) => text.clone(),
        Value::Array(parts) => parts
            .iter()
            .filter(|part| part["type"] == "text")
            .filter_map(|part| part["text"].as_str())
            .collect::<Vec<_>>()
            .join("\n"),
        _ => return None,
    };
    Some(clean_prompt(&raw)).filter(|text| !text.is_empty())
}

fn timestamp_ms(line: &Value) -> Option<i64> {
    let stamp = line["timestamp"].as_str()?;
    Some(
        chrono::DateTime::parse_from_rfc3339(stamp)
            .ok()?
            .timestamp_millis(),
    )
}

/// The last [`MAX_EVENTS`] events of transcript `session_id` of project `cwd`, oldest first.
/// Side-chain (sub-agent) lines are skipped. A turn ends where the next prompt starts and at the end.
pub fn history(config_dir: &Path, cwd: &str, session_id: &str) -> Result<Vec<Value>, AgentError> {
    if !valid_id(session_id) {
        return Err(AgentError::NotFound("invalid session id".to_string()));
    }
    let file = slug_dir(config_dir, cwd).join(format!("{session_id}.jsonl"));
    let mut reader = BufReader::new(
        fs::File::open(&file)
            .map_err(|_| AgentError::NotFound("external session not found".to_string()))?,
    );
    let mut normalizer = ClaudeStreamNormalizer::default();
    let mut events: VecDeque<Value> = VecDeque::new();
    let mut raw = Vec::new();
    loop {
        raw.clear();
        match reader.read_until(NEWLINE, &mut raw) {
            Ok(0) | Err(_) => break,
            Ok(_) => {}
        }
        let line = String::from_utf8_lossy(&raw).into_owned();
        let Ok(parsed) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        if parsed["isSidechain"] == true || parsed["isMeta"] == true {
            continue;
        }
        let ts = timestamp_ms(&parsed);
        let mut produced: Vec<Value> = Vec::new();
        match parsed["type"].as_str() {
            Some("user") => {
                if let Some(text) = prompt_text(&parsed) {
                    if !events.is_empty() && events.back().is_some_and(|e| e["kind"] != "turn_end")
                    {
                        produced.push(turn_end());
                    }
                    produced
                        .push(json!({ "kind": "user_message", "text": text, "attachments": 0 }));
                } else {
                    produced.extend(
                        normalizer
                            .events_for_line(&line)
                            .into_iter()
                            .filter_map(event_json),
                    );
                }
            }
            Some("assistant") => produced.extend(
                normalizer
                    .events_for_line(&line)
                    .into_iter()
                    .filter_map(event_json),
            ),
            _ => {}
        }
        for mut event in produced {
            if let Some(ts) = ts {
                event["ts"] = json!(ts);
            }
            events.push_back(event);
            if events.len() > MAX_EVENTS {
                events.pop_front();
            }
        }
    }
    if events.back().is_some_and(|e| e["kind"] != "turn_end") {
        events.push_back(turn_end());
        if events.len() > MAX_EVENTS {
            events.pop_front();
        }
    }
    while events.front().is_some_and(|e| e["kind"] == "tool_result") {
        events.pop_front();
    }
    Ok(events.into())
}

#[cfg(test)]
#[path = "../tests/unit/claude_history_tests.rs"]
mod tests;
