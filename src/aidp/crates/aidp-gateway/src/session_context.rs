//! Pure readers of the session stream: context usage and the agent's task list.

use crate::models::constants::session_context::{
    DEFAULT_CONTEXT_WINDOW, EXTENDED_CONTEXT_MARKERS, EXTENDED_CONTEXT_WINDOW, MAX_AGENT_TASKS,
    STATUS_DELETED, TASK_ID_MARKER, TOOL_TASK_CREATE, TOOL_TASK_UPDATE, TOOL_TODO_WRITE,
};
use crate::models::enums::AgentTaskStatus;
use crate::models::{AgentTask, ContextUsage};
use serde_json::Value;

/// Context window of a model: the extended one when its name says so, else a conservative default.
pub fn context_window(model: &str) -> u64 {
    let lower = model.to_lowercase();
    if EXTENDED_CONTEXT_MARKERS
        .iter()
        .any(|marker| lower.contains(marker))
    {
        EXTENDED_CONTEXT_WINDOW
    } else {
        DEFAULT_CONTEXT_WINDOW
    }
}

/// Context usage from an assistant message; `None` for a sub-agent message or one without usage.
pub fn context_usage(
    message: &Value,
    fallback_model: Option<&str>,
    previous: Option<&ContextUsage>,
) -> Option<ContextUsage> {
    if !message["parent_tool_use_id"].is_null() {
        return None;
    }
    let usage = message.pointer("/message/usage")?;
    let count = |key: &str| usage[key].as_u64().unwrap_or(0);
    let tokens = count("input_tokens")
        + count("cache_read_input_tokens")
        + count("cache_creation_input_tokens");
    let model = message
        .pointer("/message/model")
        .and_then(Value::as_str)
        .or(fallback_model)
        .unwrap_or_default();
    let window = context_window(model);
    let percent = ((tokens as f64 / window as f64) * 1000.0).round() / 10.0;
    Some(ContextUsage {
        tokens,
        window,
        percent,
        compactions: previous.map_or(0, |p| p.compactions),
        last_compacted_at: previous.and_then(|p| p.last_compacted_at),
    })
}

/// Records one compaction, keeping the last known fill.
pub fn record_compaction(context: &mut Option<ContextUsage>, at_ms: i64) {
    let current = context.get_or_insert_with(|| ContextUsage {
        tokens: 0,
        window: DEFAULT_CONTEXT_WINDOW,
        percent: 0.0,
        compactions: 0,
        last_compacted_at: None,
    });
    current.compactions += 1;
    current.last_compacted_at = Some(at_ms);
}

fn text_of(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Number(number) => number.to_string(),
        _ => String::new(),
    }
}

fn bound(tasks: &mut Vec<AgentTask>) {
    if tasks.len() > MAX_AGENT_TASKS {
        tasks.drain(..tasks.len() - MAX_AGENT_TASKS);
    }
}

/// Applies a task `tool_use` block; true when the list changed.
pub fn apply_task_tool_use(
    tasks: &mut Vec<AgentTask>,
    tool: &str,
    tool_use_id: &str,
    input: &Value,
) -> bool {
    match tool {
        TOOL_TODO_WRITE => {
            let Some(todos) = input["todos"].as_array() else {
                return false;
            };
            *tasks = todos
                .iter()
                .enumerate()
                .map(|(index, todo)| AgentTask {
                    id: (index + 1).to_string(),
                    subject: text_of(&todo["content"]),
                    status: todo["status"]
                        .as_str()
                        .and_then(AgentTaskStatus::parse)
                        .unwrap_or_default(),
                })
                .collect();
            bound(tasks);
            true
        }
        TOOL_TASK_CREATE => {
            tasks.push(AgentTask {
                id: tool_use_id.to_string(),
                subject: text_of(&input["subject"]),
                status: AgentTaskStatus::Pending,
            });
            bound(tasks);
            true
        }
        TOOL_TASK_UPDATE => {
            let task_id = text_of(&input["taskId"]);
            let Some(position) = tasks.iter().position(|task| task.id == task_id) else {
                return false;
            };
            let status = input["status"].as_str();
            if status == Some(STATUS_DELETED) {
                tasks.remove(position);
                return true;
            }
            let task = &mut tasks[position];
            if let Some(parsed) = status.and_then(AgentTaskStatus::parse) {
                task.status = parsed;
            }
            if let Some(subject) = input["subject"].as_str() {
                task.subject = subject.to_string();
            }
            true
        }
        _ => false,
    }
}

/// Gives a `TaskCreate` task the id its `tool_result` reports ("Task #3 created ..."); true when renamed.
pub fn apply_task_result(tasks: &mut [AgentTask], tool_use_id: &str, content: &str) -> bool {
    let Some(task) = tasks.iter_mut().find(|task| task.id == tool_use_id) else {
        return false;
    };
    let Some((_, after)) = content.split_once(TASK_ID_MARKER) else {
        return false;
    };
    let digits: String = after.chars().take_while(char::is_ascii_digit).collect();
    if digits.is_empty() {
        return false;
    }
    task.id = digits;
    true
}

#[cfg(test)]
#[path = "../tests/unit/session_context_tests.rs"]
mod tests;
