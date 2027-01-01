//! The past conversation of a Claude Code transcript, as the neutral session-event JSON a live session streams.

use crate::claude_sessions::{clean_prompt, slug_dir, valid_id};
use crate::models::claude_stream_normalizer::ClaudeStreamNormalizer;
use crate::models::constants::claude_workspace::TRANSCRIPT_EXT;
use crate::transcript;
use aidp_agents::models::enums::session_event_kind::SessionEventKind;
use aidp_agents::models::enums::turn_subtype::TurnSubtype;
use aidp_agents::session_event::session_event;
use aidp_agents::{models::enums::agent_error::AgentError, AgentEvent};
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::fs;
use std::io::{BufReader, ErrorKind};
use std::path::Path;

const MAX_EVENTS: usize = 2000;

/// The end of a past turn: a transcript records neither its cost nor its duration.
fn turn_end() -> Option<Value> {
    session_event(AgentEvent::TurnEnded {
        is_error: false,
        subtype: Some(TurnSubtype::Success.as_str().to_string()),
        result: String::new(),
        cost_usd: None,
        usage: None,
        duration_ms: None,
    })
}

fn unfinished_turn(events: &VecDeque<Value>) -> bool {
    events
        .back()
        .is_some_and(|event| event["kind"] != SessionEventKind::TurnEnd.as_str())
}

fn push_capped(events: &mut VecDeque<Value>, event: Value) {
    events.push_back(event);
    if events.len() > MAX_EVENTS {
        events.pop_front();
    }
}

/// The prompt a user line carries, harness tags removed; `None` for tool results and empty prompts.
fn prompt_text(line: &Value) -> Option<String> {
    let content = &line["message"]["content"];
    let raw = match content {
        Value::String(text) => text.clone(),
        Value::Array(parts) => parts
            .iter()
            .filter_map(transcript::text_part)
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
pub fn history(projects_dir: &Path, cwd: &str, session_id: &str) -> Result<Vec<Value>, AgentError> {
    if !valid_id(session_id) {
        return Err(AgentError::NotFound("invalid session id".to_string()));
    }
    let file = slug_dir(projects_dir, cwd).join(format!("{session_id}.{TRANSCRIPT_EXT}"));
    let reader = BufReader::new(fs::File::open(&file).map_err(|error| {
        if error.kind() == ErrorKind::NotFound {
            AgentError::NotFound("external session not found".to_string())
        } else {
            AgentError::Io(error)
        }
    })?);
    let mut normalizer = ClaudeStreamNormalizer::default();
    let mut events: VecDeque<Value> = VecDeque::new();
    for line in transcript::lines(reader, u64::MAX).flatten() {
        let Ok(parsed) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        if transcript::is_aside(&parsed) {
            continue;
        }
        let prompt = match parsed["type"].as_str() {
            Some("user") => prompt_text(&parsed),
            Some("assistant") => None,
            _ => continue,
        };
        let produced: Vec<Value> = match prompt {
            Some(text) => turn_end()
                .filter(|_| unfinished_turn(&events))
                .into_iter()
                .chain([json!({
                    "kind": SessionEventKind::UserMessage,
                    "text": text,
                    "attachments": 0,
                })])
                .collect(),
            None => normalizer
                .events_for_value(&parsed)
                .into_iter()
                .filter_map(session_event)
                .collect(),
        };
        let ts = timestamp_ms(&parsed);
        for mut event in produced {
            if let Some(ts) = ts {
                event["ts"] = json!(ts);
            }
            push_capped(&mut events, event);
        }
    }
    if unfinished_turn(&events) {
        if let Some(end) = turn_end() {
            push_capped(&mut events, end);
        }
    }
    while events
        .front()
        .is_some_and(|event| event["kind"] == SessionEventKind::ToolResult.as_str())
    {
        events.pop_front();
    }
    Ok(events.into())
}

#[cfg(test)]
#[path = "../tests/unit/claude_history_tests.rs"]
mod tests;
