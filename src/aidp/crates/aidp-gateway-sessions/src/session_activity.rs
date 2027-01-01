//! What runs inside a session right now, derived from its events: sub-agents and background runs.

use aidp_agents::models::constants::delegate_tool::DELEGATE_TOOL;
use aidp_agents::models::enums::session_event_kind::SessionEventKind;
use aidp_agents::models::model_map::ModelMap;
use aidp_api_types::{SessionActivity, SessionBackground, SessionSubagent, SubagentKind};
use serde_json::Value;
use std::collections::HashMap;

const LABEL_MAX: usize = 80;
/// Tool names that open one sub-agent, then the one that opens one per entry of its `tasks`.
const TASK_TOOL: &str = "Task";
const AGENT_TOOL: &str = "Agent";

fn str_of<'a>(event: &'a Value, key: &str) -> &'a str {
    event.get(key).and_then(Value::as_str).unwrap_or_default()
}

fn opt_str(event: &Value, key: &str) -> Option<String> {
    Some(str_of(event, key).trim().to_string()).filter(|s| !s.is_empty())
}

fn short(text: &str) -> String {
    let line = text.lines().next().unwrap_or_default().trim();
    line.chars().take(LABEL_MAX).collect()
}

fn task_label(input: &Value) -> String {
    ["description", "prompt", "subagent_type"]
        .iter()
        .map(|key| short(str_of(input, key)))
        .find(|label| !label.is_empty())
        .unwrap_or_else(|| "sous-agent".to_string())
}

/// A workflow run: id, label, latest status of each agent, last progress line.
type Run = (String, String, HashMap<String, String>, Option<String>);

/// The `toolUseId` that opened `subagent`; a delegate entry appends `#<task index>` to it.
fn tool_use_of(subagent: &SessionSubagent) -> &str {
    subagent
        .id
        .rsplit_once('#')
        .filter(|_| subagent.kind == SubagentKind::Delegate)
        .map_or(subagent.id.as_str(), |(call, _)| call)
}

/// Sub-agents still open (no `tool_result` for their `tool_use`) and workflow runs with an agent
/// still `started`, in event order.
pub fn activity_from_events(events: &[Value], model_map: &dyn Fn() -> ModelMap) -> SessionActivity {
    let mut subagents: Vec<SessionSubagent> = Vec::new();
    let mut runs: Vec<Run> = Vec::new();
    let mut open = HashMap::new();
    let mut map = None;
    for event in events {
        if track_open_subagent(&mut open, event) {
            subagents.retain(|s| open.contains_key(tool_use_of(s)));
        }
        let started_at = event.get("ts").and_then(Value::as_u64);
        match SessionEventKind::from_label(str_of(event, "kind")) {
            Some(SessionEventKind::ToolUse) => {
                let id = str_of(event, "toolUseId");
                let input = event.get("input").unwrap_or(&Value::Null);
                let parent_id = event
                    .get("parentToolUseId")
                    .and_then(Value::as_str)
                    .map(str::to_string);
                match str_of(event, "name") {
                    TASK_TOOL | AGENT_TOOL => subagents.push(SessionSubagent {
                        id: id.to_string(),
                        kind: SubagentKind::Task,
                        label: task_label(input),
                        started_at,
                        parent_id,
                        model: opt_str(input, "model"),
                        effort: opt_str(input, "effort"),
                        transcript_path: None,
                    }),
                    DELEGATE_TOOL => {
                        let tasks = input.get("tasks").and_then(Value::as_array);
                        let map = map.get_or_insert_with(model_map);
                        for (n, task) in tasks.into_iter().flatten().enumerate() {
                            let option =
                                opt_str(task, "option").or_else(|| map.default_option.clone());
                            let resolved = option.as_deref().and_then(|name| {
                                map.options.iter().find(|entry| entry.name == name)
                            });
                            subagents.push(SessionSubagent {
                                id: format!("{id}#{n}"),
                                kind: SubagentKind::Delegate,
                                label: short(str_of(task, "goal")),
                                started_at,
                                parent_id: parent_id.clone(),
                                model: opt_str(task, "model")
                                    .or_else(|| resolved.and_then(|r| r.model.clone())),
                                effort: opt_str(task, "effort")
                                    .or_else(|| resolved.and_then(|r| r.effort.clone())),
                                transcript_path: None,
                            });
                        }
                    }
                    _ => {}
                }
            }
            Some(SessionEventKind::WorkflowProgress) => {
                let run_id = str_of(event, "runId");
                let at = runs
                    .iter()
                    .position(|run| run.0 == run_id)
                    .unwrap_or_else(|| {
                        runs.push((run_id.to_string(), String::new(), HashMap::new(), None));
                        runs.len() - 1
                    });
                let run = &mut runs[at];
                let (agent, status) = (str_of(event, "agent"), str_of(event, "status"));
                if !str_of(event, "label").is_empty() {
                    run.1 = str_of(event, "label").to_string();
                }
                if !agent.is_empty() {
                    run.2.insert(agent.to_string(), status.to_string());
                }
                run.3 = Some(format!("{agent} [{}] {status}", str_of(event, "phase")));
            }
            _ => {}
        }
    }
    let background: Vec<SessionBackground> = runs
        .into_iter()
        .filter(|run| run.2.values().any(|status| status == "started"))
        .map(|(run_id, label, _, progress)| SessionBackground {
            label: if label.is_empty() {
                run_id.clone()
            } else {
                label
            },
            run_id,
            status: "running".into(),
            progress,
        })
        .collect();
    let total = u32::try_from(subagents.len() + background.len()).unwrap_or(u32::MAX);
    SessionActivity {
        subagents,
        background,
        total,
    }
}

/// Updates the open sub-agent count per `toolUseId`; returns `true` when the total changes.
pub fn track_open_subagent(open: &mut HashMap<String, usize>, event: &Value) -> bool {
    let before: usize = open.values().sum();
    let kind = SessionEventKind::from_label(str_of(event, "kind"));
    if matches!(
        kind,
        Some(SessionEventKind::TurnEnd | SessionEventKind::Error)
    ) {
        open.clear();
        return before != 0;
    }
    let id = str_of(event, "toolUseId");
    if id.is_empty() {
        return false;
    }
    match kind {
        Some(SessionEventKind::ToolUse) => match str_of(event, "name") {
            TASK_TOOL | AGENT_TOOL => {
                open.insert(id.to_string(), 1);
            }
            DELEGATE_TOOL => {
                let count = event
                    .get("input")
                    .and_then(|input| input.get("tasks"))
                    .and_then(Value::as_array)
                    .map_or(0, Vec::len);
                if count > 0 {
                    open.insert(id.to_string(), count);
                }
            }
            _ => {}
        },
        Some(SessionEventKind::ToolResult) => {
            open.remove(id);
        }
        _ => {}
    }
    open.values().sum::<usize>() != before
}

/// Adds `activeSubagents` to a serialized session when `count > 0`; the key is absent otherwise.
pub fn tag_active_subagent_count(session: &mut Value, count: usize) {
    if count > 0 {
        session["activeSubagents"] = Value::from(count);
    }
}

/// Adds `activeSubagents` to a serialized session when `events` (in-memory, live sessions only)
/// show open sub-agents; the key is absent otherwise.
pub fn tag_active_subagents(session: &mut Value, events: Option<Vec<Value>>) {
    let count = events.map_or(0, |events| {
        activity_from_events(&events, &ModelMap::default)
            .subagents
            .len()
    });
    tag_active_subagent_count(session, count);
}

#[cfg(test)]
#[path = "../tests/unit/session_activity_tests.rs"]
mod tests;
