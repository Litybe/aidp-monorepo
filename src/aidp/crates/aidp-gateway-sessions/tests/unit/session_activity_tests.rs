//! Open sub-agents and background runs derived from events.

use super::*;
use aidp_agents::models::model_map::ModelMap;
use aidp_agents::models::model_map_option::ModelMapOption;
use serde_json::json;

fn tool_use(id: &str, name: &str, input: Value) -> Value {
    json!({"kind": "tool_use", "toolUseId": id, "name": name, "input": input, "ts": 5})
}

fn tool_result(id: &str) -> Value {
    json!({"kind": "tool_result", "toolUseId": id, "content": "ok"})
}

fn progress(run: &str, agent: &str, status: &str) -> Value {
    json!({"kind": "workflow_progress", "runId": run, "label": "Lot A", "agent": agent, "phase": "build", "status": status})
}

#[test]
fn a_task_is_active_until_its_result() {
    let open = [tool_use("t1", "Task", json!({"description": "Explore"}))];
    let activity = activity_from_events(&open, &ModelMap::default);
    assert_eq!(activity.total, 1);
    assert_eq!(activity.subagents[0].label, "Explore");
    assert_eq!(activity.subagents[0].started_at, Some(5));
    let closed = [open[0].clone(), tool_result("t1")];
    assert_eq!(activity_from_events(&closed, &ModelMap::default).total, 0);
}

#[test]
fn delegate_task_yields_one_entry_per_task_and_closes_together() {
    let call = tool_use(
        "d1",
        "delegate_task",
        json!({"tasks": [{"goal": "A"}, {"goal": "B"}]}),
    );
    let activity = activity_from_events(std::slice::from_ref(&call), &ModelMap::default);
    assert_eq!(activity.subagents.len(), 2);
    assert_eq!(activity.subagents[1].id, "d1#1");
    assert_eq!(
        activity.subagents[1].kind,
        aidp_api_types::SubagentKind::Delegate
    );
    assert_eq!(
        activity_from_events(&[call, tool_result("d1")], &ModelMap::default).total,
        0
    );
}

#[test]
fn a_nested_sub_agent_keeps_its_parent() {
    let mut inner = tool_use("t2", "Agent", json!({"prompt": "Dig\nmore"}));
    inner["parentToolUseId"] = json!("t1");
    let activity = activity_from_events(
        &[tool_use("t1", "Task", json!({})), inner],
        &ModelMap::default,
    );
    assert_eq!(activity.subagents[1].parent_id.as_deref(), Some("t1"));
    assert_eq!(activity.subagents[1].label, "Dig");
}

#[test]
fn a_run_is_background_while_an_agent_is_started() {
    let running = [progress("r1", "dev", "started")];
    let activity = activity_from_events(&running, &ModelMap::default);
    assert_eq!(activity.background.len(), 1);
    assert_eq!(activity.background[0].label, "Lot A");
    assert_eq!(activity.total, 1);
    let done = [running[0].clone(), progress("r1", "dev", "completed")];
    assert_eq!(activity_from_events(&done, &ModelMap::default).total, 0);
}

#[test]
fn tagging_adds_active_subagents_only_when_some_are_open() {
    let mut open = json!({"id": "s1"});
    let events = vec![
        tool_use("t1", "Task", json!({})),
        tool_use("t2", "Agent", json!({})),
    ];
    tag_active_subagents(&mut open, Some(events));
    assert_eq!(open["activeSubagents"], 2);
    let mut cold = json!({"id": "s2"});
    tag_active_subagents(&mut cold, None);
    assert!(cold.get("activeSubagents").is_none());
    let mut done = json!({"id": "s3"});
    tag_active_subagents(
        &mut done,
        Some(vec![tool_use("t1", "Task", json!({})), tool_result("t1")]),
    );
    assert!(done.get("activeSubagents").is_none());
}

#[test]
fn tracking_open_subagents_counts_tasks_and_delegates_without_window() {
    let mut open = HashMap::new();
    assert!(track_open_subagent(
        &mut open,
        &tool_use("t1", "Task", json!({}))
    ));
    assert!(!track_open_subagent(
        &mut open,
        &tool_use("t1", "Task", json!({}))
    ));
    assert!(track_open_subagent(
        &mut open,
        &tool_use(
            "d1",
            "delegate_task",
            json!({"tasks": [{"goal": "A"}, {"goal": "B"}]})
        ),
    ));
    assert_eq!(open.values().sum::<usize>(), 3);
    assert!(!track_open_subagent(&mut open, &tool_result("unknown")));
    assert!(track_open_subagent(&mut open, &tool_result("d1")));
    assert_eq!(open.values().sum::<usize>(), 1);
    assert!(track_open_subagent(&mut open, &tool_result("t1")));
    assert_eq!(open.values().sum::<usize>(), 0);
    assert!(track_open_subagent(
        &mut open,
        &tool_use("t2", "Task", json!({}))
    ));
    assert!(track_open_subagent(&mut open, &json!({"kind": "turn_end"})));
    assert_eq!(open.values().sum::<usize>(), 0);
    assert!(!track_open_subagent(&mut open, &json!({"kind": "error"})));
}

#[test]
fn a_turn_end_or_an_error_closes_the_sub_agents_in_the_activity_view() {
    for kind in ["turn_end", "error"] {
        let events = [
            tool_use("t1", "Task", json!({})),
            tool_use("d1", "delegate_task", json!({"tasks": [{"goal": "A"}]})),
            json!({"kind": kind}),
        ];
        assert_eq!(
            activity_from_events(&events, &ModelMap::default).total,
            0,
            "{kind}"
        );
    }
}

#[test]
fn a_delegate_task_takes_the_model_and_effort_of_its_option() {
    let call = tool_use("d1", "delegate_task", json!({"tasks": [{"goal": "A"}]}));
    let models = || ModelMap {
        options: vec![ModelMapOption {
            name: "read".to_string(),
            model: Some("m1".to_string()),
            effort: Some("low".to_string()),
        }],
        default_option: Some("read".to_string()),
    };
    let activity = activity_from_events(&[call], &models);
    assert_eq!(activity.subagents[0].model.as_deref(), Some("m1"));
    assert_eq!(activity.subagents[0].effort.as_deref(), Some("low"));
}

#[test]
fn the_model_map_is_read_once_for_several_delegations() {
    let calls = [
        tool_use("d1", "delegate_task", json!({"tasks": [{"goal": "A"}]})),
        tool_use("d2", "delegate_task", json!({"tasks": [{"goal": "B"}]})),
    ];
    let reads = std::cell::Cell::new(0);
    let models = || {
        reads.set(reads.get() + 1);
        ModelMap::default()
    };
    assert_eq!(activity_from_events(&calls, &models).total, 2);
    assert_eq!(reads.get(), 1);
}
