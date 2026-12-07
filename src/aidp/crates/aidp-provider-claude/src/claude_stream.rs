//! The stream-json messages `claude` writes, turned into provider-neutral [`AgentEvent`]s.

use aidp_agents::{
    output_text, AgentEvent, AgentTask, AgentTaskStatus, RateLimitWindow, TokenUsage,
};
use aidp_core::sync::lock;
use serde::de::DeserializeOwned;
use serde_json::{json, Value};

use crate::claude_provider::QuestionCell;
pub use crate::models::claude_stream_normalizer::ClaudeStreamNormalizer;
use crate::models::constants::claude_profile::ASK_USER_QUESTION_TOOL;
use crate::models::constants::claude_stream::{
    DEFAULT_NOTICE_SUBTYPE, FIELD_AGENTS, FIELD_CONTENT, FIELD_DURATION_MS, FIELD_ID, FIELD_INPUT,
    FIELD_IS_ERROR, FIELD_IS_USING_OVERAGE, FIELD_MCP_SERVERS, FIELD_MESSAGE, FIELD_MODEL,
    FIELD_NAME, FIELD_PARENT_TOOL_USE_ID, FIELD_PERMISSION_MODE, FIELD_QUESTIONS,
    FIELD_RATE_LIMIT_INFO, FIELD_REQUEST, FIELD_REQUEST_ID, FIELD_RESETS_AT, FIELD_RESULT,
    FIELD_SESSION_ID, FIELD_SKILLS, FIELD_SLASH_COMMANDS, FIELD_STATUS, FIELD_SUBJECT,
    FIELD_SUBTYPE, FIELD_TASK_ID, FIELD_TEXT, FIELD_THINKING, FIELD_TODOS, FIELD_TOOLS,
    FIELD_TOOL_NAME, FIELD_TOOL_USE_ID, FIELD_TOTAL_COST_USD, FIELD_TYPE, FIELD_UNIFIED_WINDOWS,
    FIELD_USAGE, FIELD_UTILIZATION, FIVE_HOUR_WINDOW, INIT_SUBTYPE, MAX_AGENT_TASKS,
    SEVEN_DAY_WINDOW, STATUS_DELETED, SUBTYPE_COMPACT_BOUNDARY, TASK_ID_MARKER, TOOL_TASK_CREATE,
    TOOL_TASK_UPDATE, TOOL_TODO_WRITE, UNKNOWN_RATE_LIMIT_STATUS, USAGE_CACHE_CREATION,
    USAGE_CACHE_READ, USAGE_INPUT, USAGE_OUTPUT, WORKFLOW_TOOL,
};
use crate::models::enums::{ContentBlockType, ControlSubtype, StreamMessageType};
use crate::models::ClaudeQuestionState;

fn content_blocks(message: &Value) -> Vec<&Value> {
    message
        .get(FIELD_MESSAGE)
        .and_then(|inner| inner.get(FIELD_CONTENT))
        .and_then(Value::as_array)
        .map(|blocks| blocks.iter().collect())
        .unwrap_or_default()
}

/// Reads `field` of `value` as the enum `T`, or `None` when absent or not a variant of `T`.
fn field_as<T: DeserializeOwned>(value: &Value, field: &str) -> Option<T> {
    serde_json::from_value(value.get(field)?.clone()).ok()
}

fn text_of(block: &Value, field: &str) -> String {
    block
        .get(field)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

fn optional_text(block: &Value, field: &str) -> Option<String> {
    block.get(field).and_then(Value::as_str).map(str::to_string)
}

fn token_count(usage: &Value, field: &str) -> u64 {
    usage.get(field).and_then(Value::as_u64).unwrap_or(0)
}

fn scalar_text(value: &Value) -> String {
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
            let Some(todos) = input[FIELD_TODOS].as_array() else {
                return false;
            };
            *tasks = todos
                .iter()
                .enumerate()
                .map(|(index, todo)| AgentTask {
                    id: (index + 1).to_string(),
                    subject: scalar_text(&todo["content"]),
                    status: serde_json::from_value(todo[FIELD_STATUS].clone()).unwrap_or_default(),
                })
                .collect();
            bound(tasks);
            true
        }
        TOOL_TASK_CREATE => {
            tasks.push(AgentTask {
                id: tool_use_id.to_string(),
                subject: scalar_text(&input[FIELD_SUBJECT]),
                status: AgentTaskStatus::Pending,
            });
            bound(tasks);
            true
        }
        TOOL_TASK_UPDATE => {
            let task_id = scalar_text(&input[FIELD_TASK_ID]);
            let Some(position) = tasks.iter().position(|task| task.id == task_id) else {
                return false;
            };
            let status = input[FIELD_STATUS].as_str();
            if status == Some(STATUS_DELETED) {
                tasks.remove(position);
                return true;
            }
            let task = &mut tasks[position];
            if let Some(parsed) = status.and_then(|status| {
                serde_json::from_value::<AgentTaskStatus>(Value::from(status)).ok()
            }) {
                task.status = parsed;
            }
            if let Some(subject) = input[FIELD_SUBJECT].as_str() {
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

fn system_events(message: &Value) -> Vec<AgentEvent> {
    let subtype = message.get(FIELD_SUBTYPE).and_then(Value::as_str);
    let provider_session_id = optional_text(message, FIELD_SESSION_ID);
    let model = optional_text(message, FIELD_MODEL);
    let permission_mode = optional_text(message, FIELD_PERMISSION_MODE)
        .map(crate::claude_provider::neutral_mode_name);
    let tools = message.get(FIELD_TOOLS).cloned().unwrap_or(Value::Null);
    if subtype == Some(INIT_SUBTYPE) {
        let listed = |field: &str| message.get(field).cloned().unwrap_or_else(|| json!([]));
        let offered = [
            FIELD_SLASH_COMMANDS,
            FIELD_SKILLS,
            FIELD_MCP_SERVERS,
            FIELD_AGENTS,
        ]
        .iter()
        .any(|field| message.get(*field).is_some());
        let started = AgentEvent::SessionStarted {
            provider_session_id,
            model,
            permission_mode,
            tools,
        };
        if !offered {
            return vec![started];
        }
        return vec![
            AgentEvent::Capabilities {
                slash_commands: listed(FIELD_SLASH_COMMANDS),
                skills: listed(FIELD_SKILLS),
                mcp_servers: listed(FIELD_MCP_SERVERS),
                agents: listed(FIELD_AGENTS),
            },
            started,
        ];
    }
    let mut events = vec![AgentEvent::Notice {
        subtype: subtype.unwrap_or(DEFAULT_NOTICE_SUBTYPE).to_string(),
        provider_session_id,
        model,
        permission_mode,
        tools,
    }];
    if subtype == Some(SUBTYPE_COMPACT_BOUNDARY) {
        events.push(AgentEvent::Compacted);
    }
    events
}

/// Wraps the conversation events of a sub-agent message (`parent_tool_use_id` set) under its parent tool use.
fn nest_sub_agent(message: &Value, events: Vec<AgentEvent>) -> Vec<AgentEvent> {
    let Some(parent) = optional_text(message, FIELD_PARENT_TOOL_USE_ID) else {
        return events;
    };
    events
        .into_iter()
        .map(|event| match event {
            AgentEvent::Text { .. }
            | AgentEvent::Thinking { .. }
            | AgentEvent::ToolUse { .. }
            | AgentEvent::ToolResult { .. }
            | AgentEvent::Question { .. } => AgentEvent::Nested {
                parent_tool_use_id: parent.clone(),
                event: Box::new(event),
            },
            other => other,
        })
        .collect()
}

fn context_event(message: &Value) -> Option<AgentEvent> {
    if message
        .get(FIELD_PARENT_TOOL_USE_ID)
        .is_some_and(|parent| !parent.is_null())
    {
        return None;
    }
    let inner = message.get(FIELD_MESSAGE)?;
    let usage = inner.get(FIELD_USAGE)?;
    Some(AgentEvent::ContextUsage {
        tokens: token_count(usage, USAGE_INPUT)
            + token_count(usage, USAGE_CACHE_READ)
            + token_count(usage, USAGE_CACHE_CREATION),
        model: optional_text(inner, FIELD_MODEL),
        window: None,
    })
}

fn result_event(message: &Value) -> AgentEvent {
    AgentEvent::TurnEnded {
        is_error: message
            .get(FIELD_IS_ERROR)
            .and_then(Value::as_bool)
            .unwrap_or(false),
        subtype: optional_text(message, FIELD_SUBTYPE),
        result: text_of(message, FIELD_RESULT),
        cost_usd: message.get(FIELD_TOTAL_COST_USD).and_then(Value::as_f64),
        usage: message.get(FIELD_USAGE).map(|usage| TokenUsage {
            input: token_count(usage, USAGE_INPUT),
            output: token_count(usage, USAGE_OUTPUT),
            cache_creation: token_count(usage, USAGE_CACHE_CREATION),
            cache_read: token_count(usage, USAGE_CACHE_READ),
        }),
        duration_ms: message.get(FIELD_DURATION_MS).and_then(Value::as_u64),
    }
}

fn rate_limit_events(message: &Value) -> Vec<AgentEvent> {
    let Some(info) = message.get(FIELD_RATE_LIMIT_INFO) else {
        return Vec::new();
    };
    let window = |name: &str| -> Option<RateLimitWindow> {
        let window = info.get(FIELD_UNIFIED_WINDOWS)?.get(name)?;
        Some(RateLimitWindow {
            utilization: window[FIELD_UTILIZATION].as_f64().unwrap_or(0.0),
            resets_at: window[FIELD_RESETS_AT].as_i64().unwrap_or(0),
        })
    };
    vec![AgentEvent::RateLimit {
        status: info[FIELD_STATUS]
            .as_str()
            .unwrap_or(UNKNOWN_RATE_LIMIT_STATUS)
            .to_string(),
        is_using_overage: info[FIELD_IS_USING_OVERAGE].as_bool().unwrap_or(false),
        five_hour: window(FIVE_HOUR_WINDOW),
        seven_day: window(SEVEN_DAY_WINDOW),
    }]
}

impl ClaudeStreamNormalizer {
    /// A normalizer that records the questions it sees in `questions`, for the control that answers them.
    pub fn with_questions(questions: QuestionCell) -> Self {
        Self {
            questions,
            ..Self::default()
        }
    }

    fn control_request_events(&mut self, message: &Value) -> Vec<AgentEvent> {
        let mut events = vec![AgentEvent::Raw(message.clone())];
        let request = message.get(FIELD_REQUEST).unwrap_or(&Value::Null);
        if field_as(request, FIELD_SUBTYPE) != Some(ControlSubtype::CanUseTool) {
            return events;
        }
        let id = text_of(message, FIELD_REQUEST_ID);
        let tool = text_of(request, FIELD_TOOL_NAME);
        let input = request.get(FIELD_INPUT).cloned().unwrap_or(Value::Null);
        if tool != ASK_USER_QUESTION_TOOL {
            events.push(AgentEvent::PermissionRequest { id, tool, input });
            return events;
        }
        let questions = input
            .get(FIELD_QUESTIONS)
            .cloned()
            .unwrap_or_else(|| json!([]));
        lock(&self.questions).push(ClaudeQuestionState {
            id: id.clone(),
            control_request_id: Some(id.clone()),
            questions: questions.clone(),
        });
        events.push(AgentEvent::QuestionRequest { id, questions });
        events
    }

    /// Events of one stdout line; a line that is not JSON becomes a log line.
    pub fn events_for_line(&mut self, line: &str) -> Vec<AgentEvent> {
        match serde_json::from_str::<Value>(line) {
            Ok(message) => self.events_for_message(&message),
            Err(_) => vec![AgentEvent::Log {
                line: line.to_string(),
            }],
        }
    }

    fn events_for_message(&mut self, message: &Value) -> Vec<AgentEvent> {
        if let Value::String(line) = message {
            return vec![AgentEvent::Log { line: line.clone() }];
        }
        match field_as(message, FIELD_TYPE) {
            Some(StreamMessageType::System) => system_events(message),
            Some(StreamMessageType::Assistant) => {
                let events = self.assistant_events(message);
                nest_sub_agent(message, events)
            }
            Some(StreamMessageType::User) => {
                let events = self.user_events(message);
                nest_sub_agent(message, events)
            }
            Some(StreamMessageType::Result) => {
                lock(&self.questions).clear();
                vec![result_event(message)]
            }
            Some(StreamMessageType::RateLimitEvent) => rate_limit_events(message),
            Some(StreamMessageType::ControlRequest) => self.control_request_events(message),
            _ => vec![AgentEvent::Raw(message.clone())],
        }
    }

    fn assistant_events(&mut self, message: &Value) -> Vec<AgentEvent> {
        let mut events: Vec<AgentEvent> = context_event(message).into_iter().collect();
        for block in content_blocks(message) {
            match field_as::<ContentBlockType>(block, FIELD_TYPE) {
                Some(ContentBlockType::Text) => {
                    let text = text_of(block, FIELD_TEXT);
                    if !text.is_empty() {
                        events.push(AgentEvent::Text { text });
                    }
                }
                Some(ContentBlockType::Thinking) => {
                    let text = text_of(block, FIELD_THINKING);
                    if !text.is_empty() {
                        events.push(AgentEvent::Thinking { text });
                    }
                }
                Some(ContentBlockType::ToolUse) => self.tool_use_events(block, &mut events),
                _ => {}
            }
        }
        events
    }

    fn tool_use_events(&mut self, block: &Value, events: &mut Vec<AgentEvent>) {
        let id = text_of(block, FIELD_ID);
        let name = text_of(block, FIELD_NAME);
        let input = block.get(FIELD_INPUT).cloned().unwrap_or(Value::Null);
        if name == ASK_USER_QUESTION_TOOL {
            let questions = input
                .get(FIELD_QUESTIONS)
                .cloned()
                .unwrap_or_else(|| json!([]));
            lock(&self.questions).push(ClaudeQuestionState {
                id: id.clone(),
                control_request_id: None,
                questions: questions.clone(),
            });
            events.push(AgentEvent::Question { id, questions });
            return;
        }
        if name == WORKFLOW_TOOL {
            self.workflow_tool_uses.insert(id.clone());
        }
        if apply_task_tool_use(&mut self.tasks, &name, &id, &input) {
            events.push(AgentEvent::TasksChanged {
                tasks: self.tasks.clone(),
            });
        }
        events.push(AgentEvent::ToolUse { id, name, input });
    }

    fn user_events(&mut self, message: &Value) -> Vec<AgentEvent> {
        let mut events = Vec::new();
        for block in content_blocks(message) {
            if field_as(block, FIELD_TYPE) != Some(ContentBlockType::ToolResult) {
                continue;
            }
            let id = text_of(block, FIELD_TOOL_USE_ID);
            let output = block.get(FIELD_CONTENT).cloned().unwrap_or(Value::Null);
            let content = output_text(&output);
            events.push(AgentEvent::ToolResult {
                id: id.clone(),
                output,
                is_error: block
                    .get(FIELD_IS_ERROR)
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
            });
            if apply_task_result(&mut self.tasks, &id, &content) {
                events.push(AgentEvent::TasksChanged {
                    tasks: self.tasks.clone(),
                });
            }
            if self.workflow_tool_uses.contains(&id) {
                if let Some((run_id, transcript_dir)) =
                    crate::workflow_launch::parse_workflow_launch(&content)
                {
                    events.push(AgentEvent::BackgroundRunStarted {
                        run_id,
                        transcript_dir,
                    });
                }
            }
        }
        events
    }
}

#[cfg(test)]
#[path = "../tests/unit/claude_stream_tests.rs"]
mod tests;
