//! What runs inside a session right now, derived from its events: sub-agents and background runs.

use aidp_api_types::{SessionActivity, SessionBackground, SessionSubagent};
use serde_json::Value;
use std::collections::HashMap;

const LABEL_MAX: usize = 80;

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

/// Sub-agents still open (no `tool_result` for their `tool_use`) and workflow runs with an agent
/// still `started`, in event order.
pub fn activity_from_events(events: &[Value]) -> SessionActivity {
    let mut subagents: Vec<SessionSubagent> = Vec::new();
    let mut runs: Vec<Run> = Vec::new();
    for event in events {
        let started_at = event.get("ts").and_then(Value::as_u64);
        match str_of(event, "kind") {
            "tool_use" => {
                let id = str_of(event, "toolUseId");
                let input = event.get("input").unwrap_or(&Value::Null);
                let parent_id = event
                    .get("parentToolUseId")
                    .and_then(Value::as_str)
                    .map(str::to_string);
                match str_of(event, "name") {
                    "Task" | "Agent" => subagents.push(SessionSubagent {
                        id: id.to_string(),
                        kind: "task".into(),
                        label: task_label(input),
                        started_at,
                        parent_id,
                        model: opt_str(input, "model"),
                        effort: opt_str(input, "effort"),
                        transcript_path: None,
                    }),
                    "delegate_task" => {
                        let tasks = input.get("tasks").and_then(Value::as_array);
                        let map = aidp_provider_hermes::hermes_config::parse_model_map(
                            &aidp_provider_hermes::hermes_config::read_config().unwrap_or_default(),
                        );
                        for (n, task) in tasks.into_iter().flatten().enumerate() {
                            let option = str_of(task, "option");
                            let resolved = map.iter().find(|entry| entry.name == option);
                            subagents.push(SessionSubagent {
                                id: format!("{id}#{n}"),
                                kind: "delegate".into(),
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
            "tool_result" => {
                let id = str_of(event, "toolUseId");
                let prefix = format!("{id}#");
                subagents.retain(|s| s.id != id && !s.id.starts_with(&prefix));
            }
            "workflow_progress" => {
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

/// Adds `activeSubagents` to a serialized session when `events` (in-memory, live sessions only)
/// show open sub-agents; the key is absent otherwise.
pub fn tag_active_subagents(session: &mut Value, events: Option<Vec<Value>>) {
    let count = events.map_or(0, |events| activity_from_events(&events).subagents.len());
    if count > 0 {
        session["activeSubagents"] = Value::from(count);
    }
}

#[cfg(test)]
#[path = "tests/units/session_activity_tests.rs"]
mod tests;
