use super::*;
use crate::models::constants::claude_stream::MAX_AGENT_TASKS;
use aidp_agents::AgentTaskStatus;
use serde_json::json;

fn events(lines: &[Value]) -> Vec<AgentEvent> {
    let mut normalizer = ClaudeStreamNormalizer::default();
    lines
        .iter()
        .flat_map(|line| normalizer.events_for_line(&line.to_string()))
        .collect()
}

#[test]
fn context_sums_input_and_cache_tokens_and_skips_sub_agents() {
    let usage = json!({"input_tokens": 10, "cache_read_input_tokens": 90, "cache_creation_input_tokens": 7});
    let main = json!({"type": "assistant", "parent_tool_use_id": null, "message": {"model": "m", "usage": usage}});
    let sub =
        json!({"type": "assistant", "parent_tool_use_id": "toolu_1", "message": {"usage": usage}});
    assert_eq!(
        events(&[main, sub, json!({"type": "assistant", "message": {}})]),
        vec![AgentEvent::ContextUsage {
            tokens: 107,
            model: Some("m".to_string()),
            window: None
        }]
    );
}

#[test]
fn system_messages_become_start_notice_and_compaction() {
    let init = json!({"type": "system", "subtype": "init", "session_id": "s", "model": "m", "permissionMode": "plan", "tools": ["Bash"]});
    let compact = json!({"type": "system", "subtype": "compact_boundary"});
    let bare = json!({"type": "system"});
    let produced = events(&[init, compact, bare]);
    assert_eq!(produced.len(), 4);
    assert!(
        matches!(&produced[0], AgentEvent::SessionStarted { provider_session_id: Some(id), permission_mode: Some(mode), .. } if id == "s" && mode == "plan")
    );
    assert!(
        matches!(&produced[1], AgentEvent::Notice { subtype, .. } if subtype == "compact_boundary")
    );
    assert_eq!(produced[2], AgentEvent::Compacted);
    assert!(matches!(&produced[3], AgentEvent::Notice { subtype, .. } if subtype == "info"));
}

#[test]
fn unknown_messages_stay_raw_and_plain_lines_become_logs() {
    let unknown = json!({"type": "stream_event"});
    let mut normalizer = ClaudeStreamNormalizer::default();
    assert_eq!(
        normalizer.events_for_line(&unknown.to_string()),
        vec![AgentEvent::Raw(unknown)]
    );
    assert_eq!(
        normalizer.events_for_line("plain"),
        vec![AgentEvent::Log {
            line: "plain".to_string()
        }]
    );
}

#[test]
fn ask_user_question_and_task_tools_become_neutral_events() {
    let assistant = json!({"type": "assistant", "message": {"content": [
        {"type": "tool_use", "id": "q", "name": "AskUserQuestion", "input": {"questions": [{"question": "A?"}]}},
        {"type": "tool_use", "id": "t", "name": "TaskCreate", "input": {"subject": "write"}}
    ]}});
    let result = json!({"type": "user", "message": {"content": [
        {"type": "tool_result", "tool_use_id": "t", "content": "Task #4 created"}
    ]}});
    let produced = events(&[assistant, result]);
    assert!(matches!(&produced[0], AgentEvent::Question { id, .. } if id == "q"));
    assert!(matches!(&produced[1], AgentEvent::TasksChanged { tasks } if tasks[0].id == "t"));
    assert!(matches!(&produced[2], AgentEvent::ToolUse { name, .. } if name == "TaskCreate"));
    assert!(matches!(&produced[3], AgentEvent::ToolResult { id, .. } if id == "t"));
    assert!(matches!(&produced[4], AgentEvent::TasksChanged { tasks } if tasks[0].id == "4"));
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

fn question_assistant(id: &str) -> Value {
    json!({"type": "assistant", "message": {"content": [
        {"type": "tool_use", "id": id, "name": "AskUserQuestion", "input": {"questions": [{"question": "A?"}]}}
    ]}})
}

fn question_control_request(id: &str) -> Value {
    json!({"type": "control_request", "request_id": id, "request": {
        "subtype": "can_use_tool", "tool_name": "AskUserQuestion",
        "input": {"questions": [{"question": "A?"}]}
    }})
}

fn question_states(questions: &QuestionCell) -> Vec<String> {
    lock(questions)
        .iter()
        .map(|state| state.id.clone())
        .collect()
}

/// A line that is a JSON string is the log line it carries.
#[test]
fn a_json_string_line_becomes_a_log() {
    let mut normalizer = ClaudeStreamNormalizer::default();
    assert_eq!(
        normalizer.events_for_line("\"x\""),
        vec![AgentEvent::Log {
            line: "x".to_string()
        }]
    );
}

/// The provider never decides between asking and attaching: each source raises its own event.
#[test]
fn a_question_request_and_its_tool_use_each_raise_their_own_event_in_any_order() {
    let produced = events(&[question_control_request("r"), question_assistant("q")]);
    assert!(matches!(&produced[1], AgentEvent::QuestionRequest { id, .. } if id == "r"));
    assert!(matches!(&produced[2], AgentEvent::Question { id, .. } if id == "q"));
    assert!(!produced[..2]
        .iter()
        .any(|event| matches!(event, AgentEvent::Question { .. })));
}

/// Questions nobody answered are dropped when the turn ends.
#[test]
fn the_end_of_a_turn_drops_the_unanswered_questions() {
    let questions = QuestionCell::default();
    let mut normalizer = ClaudeStreamNormalizer::with_questions(questions.clone());
    normalizer.events_for_line(&question_assistant("q").to_string());
    normalizer.events_for_line(&question_control_request("r").to_string());
    assert_eq!(question_states(&questions), vec!["q", "r"]);
    normalizer.events_for_line(&json!({"type": "result", "result": ""}).to_string());
    assert!(question_states(&questions).is_empty());
}

#[test]
fn init_exposes_capabilities_before_the_start() {
    let init = json!({"type": "system", "subtype": "init", "session_id": "s", "slash_commands": ["compact"], "skills": ["pdf"], "mcp_servers": [{"name": "m", "status": "connected"}], "agents": ["Explore"]});
    let produced = events(&[init]);
    assert_eq!(
        produced[0],
        AgentEvent::Capabilities {
            slash_commands: json!(["compact"]),
            skills: json!(["pdf"]),
            mcp_servers: json!([{"name": "m", "status": "connected"}]),
            agents: json!(["Explore"]),
        }
    );
    assert!(matches!(produced[1], AgentEvent::SessionStarted { .. }));
}

#[test]
fn sub_agent_messages_nest_under_their_parent_tool_use() {
    let sub = json!({"type": "assistant", "parent_tool_use_id": "toolu_1", "message": {"content": [
        {"type": "text", "text": "x"},
        {"type": "tool_use", "id": "t2", "name": "Read", "input": {}}]}});
    let result = json!({"type": "user", "parent_tool_use_id": "toolu_1", "message": {"content": [
        {"type": "tool_result", "tool_use_id": "t2", "content": "ok"}]}});
    let main = json!({"type": "assistant", "parent_tool_use_id": null, "message": {"content": [{"type": "text", "text": "y"}]}});
    let produced = events(&[sub, result, main]);
    assert_eq!(produced.len(), 4);
    for event in &produced[..3] {
        assert!(
            matches!(event, AgentEvent::Nested { parent_tool_use_id, .. } if parent_tool_use_id == "toolu_1")
        );
    }
    assert!(matches!(&produced[3], AgentEvent::Text { text } if text == "y"));
}

/// A field of an unexpected type reads as absent; the rest of the line still counts.
#[test]
fn a_mistyped_field_does_not_drop_the_rest_of_its_line() {
    let usage = json!({"input_tokens": 3, "output_tokens": "many"});
    let result = json!({"type": "result", "duration_ms": "slow", "result": "done", "usage": usage});
    assert_eq!(
        events(&[result]),
        vec![AgentEvent::TurnEnded {
            is_error: false,
            subtype: None,
            result: "done".to_string(),
            cost_usd: None,
            usage: Some(aidp_agents::models::token_usage::TokenUsage {
                input: 3,
                output: 0,
                cache_creation: 0,
                cache_read: 0,
            }),
            duration_ms: None,
        }]
    );
}
