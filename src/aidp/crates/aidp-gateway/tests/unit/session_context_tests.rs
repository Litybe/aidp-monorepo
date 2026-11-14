use super::*;
use serde_json::json;

fn assistant(model: &str, input: u64, cache_read: u64, cache_create: u64) -> Value {
    json!({
        "type": "assistant",
        "parent_tool_use_id": null,
        "message": {
            "model": model,
            "usage": {
                "input_tokens": input,
                "cache_read_input_tokens": cache_read,
                "cache_creation_input_tokens": cache_create,
                "output_tokens": 900
            }
        }
    })
}

#[test]
fn context_sums_input_and_cache_tokens_against_the_window() {
    let usage = context_usage(&assistant("claude-opus-4", 10, 90_000, 70_000), None, None).unwrap();
    assert_eq!(usage.tokens, 160_010);
    assert_eq!(usage.window, DEFAULT_CONTEXT_WINDOW);
    assert_eq!(usage.percent, 80.0);
}

#[test]
fn extended_model_name_selects_the_big_window() {
    let usage = context_usage(&assistant("claude-opus-4[1m]", 0, 500_000, 0), None, None).unwrap();
    assert_eq!(usage.window, EXTENDED_CONTEXT_WINDOW);
    assert_eq!(usage.percent, 50.0);
}

#[test]
fn context_ignores_sub_agent_messages_and_missing_usage() {
    let mut sub = assistant("m", 1, 1, 1);
    sub["parent_tool_use_id"] = json!("toolu_1");
    assert!(context_usage(&sub, None, None).is_none());
    assert!(context_usage(&json!({"message": {}}), None, None).is_none());
}

#[test]
fn compaction_is_counted_and_survives_the_next_message() {
    let mut context = None;
    record_compaction(&mut context, 42);
    let next = context_usage(&assistant("m", 5, 0, 0), None, context.as_ref()).unwrap();
    assert_eq!(next.compactions, 1);
    assert_eq!(next.last_compacted_at, Some(42));
}

#[test]
fn todo_write_replaces_the_whole_list() {
    let mut tasks = Vec::new();
    let input = json!({"todos": [
        {"content": "a", "status": "completed", "activeForm": "A"},
        {"content": "b", "status": "in_progress", "activeForm": "B"},
        {"content": "c", "status": "pending", "activeForm": "C"}
    ]});
    assert!(apply_task_tool_use(&mut tasks, "TodoWrite", "t1", &input));
    assert_eq!(tasks.len(), 3);
    assert_eq!(tasks[1].status, AgentTaskStatus::InProgress);
    assert_eq!(tasks[2].id, "3");
    apply_task_tool_use(&mut tasks, "TodoWrite", "t2", &json!({"todos": []}));
    assert!(tasks.is_empty());
}

#[test]
fn task_create_takes_its_id_from_the_result_then_update_targets_it() {
    let mut tasks = Vec::new();
    apply_task_tool_use(
        &mut tasks,
        "TaskCreate",
        "toolu_9",
        &json!({"subject": "write"}),
    );
    assert_eq!(tasks[0].id, "toolu_9");
    assert!(apply_task_result(
        &mut tasks,
        "toolu_9",
        "Task #12 created successfully: write"
    ));
    assert_eq!(tasks[0].id, "12");
    assert!(apply_task_tool_use(
        &mut tasks,
        "TaskUpdate",
        "toolu_10",
        &json!({"taskId": "12", "status": "in_progress"})
    ));
    assert_eq!(tasks[0].status, AgentTaskStatus::InProgress);
    assert!(apply_task_tool_use(
        &mut tasks,
        "TaskUpdate",
        "toolu_11",
        &json!({"taskId": 12, "status": "deleted"})
    ));
    assert!(tasks.is_empty());
}

#[test]
fn unknown_task_update_and_other_tools_change_nothing() {
    let mut tasks = Vec::new();
    assert!(!apply_task_tool_use(
        &mut tasks,
        "TaskUpdate",
        "t",
        &json!({"taskId": "1"})
    ));
    assert!(!apply_task_tool_use(&mut tasks, "Bash", "t", &json!({})));
    assert!(!apply_task_result(&mut tasks, "t", "Task #1"));
}

#[test]
fn the_list_keeps_only_the_last_tasks() {
    let mut tasks = Vec::new();
    for index in 0..(MAX_AGENT_TASKS + 5) {
        apply_task_tool_use(
            &mut tasks,
            "TaskCreate",
            &format!("id{index}"),
            &json!({"subject": "s"}),
        );
    }
    assert_eq!(tasks.len(), MAX_AGENT_TASKS);
    assert_eq!(tasks[0].id, "id5");
}
