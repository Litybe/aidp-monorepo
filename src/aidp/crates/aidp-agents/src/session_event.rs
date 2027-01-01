//! The JSON of the session events an agent event raises, shared by live sessions and past transcripts.

use serde_json::{json, Value};

use crate::models::agent_image::AgentImage;
use crate::models::enums::agent_event::AgentEvent;
use crate::models::enums::session_event_kind::SessionEventKind;
use crate::output_text::output_text;

const PLACEHOLDER: &str = "[image]";

/// The session event of a text, thinking, tool, question or turn-end event; `None` for any other.
pub fn session_event(event: AgentEvent) -> Option<Value> {
    Some(match event {
        AgentEvent::Text { text } => json!({ "kind": SessionEventKind::Text, "text": text }),
        AgentEvent::Thinking { text } => {
            json!({ "kind": SessionEventKind::Thinking, "text": text })
        }
        AgentEvent::ToolUse { id, name, input } => {
            json!({ "kind": SessionEventKind::ToolUse, "toolUseId": id, "name": name, "input": input })
        }
        AgentEvent::ToolResult {
            id,
            output,
            is_error,
        } => json!({
            "kind": SessionEventKind::ToolResult,
            "toolUseId": id,
            "content": output_text(&split_images(&output).0),
            "isError": is_error,
        }),
        AgentEvent::Question { id, questions } => question_event(&id, &questions),
        AgentEvent::TurnEnded {
            is_error,
            subtype,
            result,
            cost_usd,
            duration_ms,
            ..
        } => json!({
            "kind": SessionEventKind::TurnEnd,
            "result": result,
            "subtype": subtype,
            "isError": is_error,
            "costUsd": cost_usd,
            "durationMs": duration_ms,
        }),
        _ => return None,
    })
}

/// The session event of the `questions` asked by the tool use or request `id`.
pub fn question_event(id: &str, questions: &Value) -> Value {
    json!({ "kind": SessionEventKind::Question, "toolUseId": id, "questions": questions })
}

/// The image block of a tool output, in MCP (`data`+`mimeType`) or Claude (`source.data`) shape.
fn inline_of(block: &Value) -> Option<AgentImage> {
    if block["type"] != "image" {
        return None;
    }
    let source = block.get("source").unwrap_or(block);
    let data = source["data"].as_str()?;
    let media = source["media_type"]
        .as_str()
        .or_else(|| source["mimeType"].as_str())?;
    Some(AgentImage {
        media_type: media.to_string(),
        data_base64: data.to_string(),
    })
}

/// A tool output without its image blocks (each replaced by a text `[image]`) and those images.
pub fn split_images(output: &Value) -> (Value, Vec<AgentImage>) {
    let Some(blocks) = output.as_array() else {
        return (output.clone(), Vec::new());
    };
    let mut images = Vec::new();
    let kept = blocks
        .iter()
        .map(|block| match inline_of(block) {
            Some(image) => {
                images.push(image);
                json!({"type": "text", "text": PLACEHOLDER})
            }
            None => block.clone(),
        })
        .collect();
    (Value::Array(kept), images)
}

#[cfg(test)]
#[path = "../tests/unit/session_event_tests.rs"]
mod tests;
