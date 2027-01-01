//! The stream-json messages `claude` writes, turned into provider-neutral [`AgentEvent`]s.

use aidp_agents::models::enums::turn_subtype::TurnSubtype;
use aidp_agents::{
    models::{
        enums::permission_mode::PermissionMode, rate_limit_window::RateLimitWindow,
        token_usage::TokenUsage,
    },
    output_text::output_text,
    AgentEvent, AgentTask, AgentTaskStatus,
};
use aidp_util::sync::lock;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer};
use serde_json::{json, Value};

use crate::models::claude_stream_normalizer::ClaudeStreamNormalizer;
use crate::models::constants::claude_profile::ASK_USER_QUESTION_TOOL;
use crate::models::constants::claude_stream::{
    DEFAULT_NOTICE_SUBTYPE, MAX_AGENT_TASKS, STATUS_DELETED, SUBTYPE_COMPACT_BOUNDARY,
    TASK_ID_MARKER, TOOL_TASK_CREATE, TOOL_TASK_UPDATE, TOOL_TODO_WRITE, UNKNOWN_RATE_LIMIT_STATUS,
    WORKFLOW_TOOL,
};
use crate::models::enums::{ContentBlockType, ControlSubtype, StreamMessageType};
use crate::models::question_cell::QuestionCell;
use crate::models::stream_block::StreamBlock;
use crate::models::stream_control_request::StreamControlRequest;
use crate::models::stream_line::StreamLine;
use crate::models::stream_message_body::StreamMessageBody;
use crate::models::stream_rate_limit::StreamRateLimit;
use crate::models::stream_rate_window::StreamRateWindow;
use crate::models::stream_rate_windows::StreamRateWindows;
use crate::models::stream_tool_input::StreamToolInput;
use crate::models::usage_block::UsageBlock;
use crate::models::ClaudeQuestionState;

/// A field of an unexpected type reads as absent, so it never costs the rest of its object.
pub(crate) fn lenient<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: DeserializeOwned + Default,
{
    let value = Value::deserialize(deserializer)?;
    Ok(serde_json::from_value(value).unwrap_or_default())
}

/// Keeps an explicit `null` apart from an absent key.
pub(crate) fn present<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Value>, D::Error> {
    Value::deserialize(deserializer).map(Some)
}

/// The keys of `value` that `T` names; all of `T`'s defaults when it is not an object.
pub(crate) fn read<T: DeserializeOwned + Default>(value: &Value) -> T {
    if !value.is_object() {
        return T::default();
    }
    T::deserialize(value).unwrap_or_default()
}

fn content_blocks(line: &StreamLine) -> Vec<StreamBlock> {
    read::<StreamMessageBody>(&line.message)
        .content
        .as_array()
        .map(|blocks| blocks.iter().map(read).collect())
        .unwrap_or_default()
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
    let fields: StreamToolInput = read(input);
    match tool {
        TOOL_TODO_WRITE => {
            let Some(todos) = fields.todos else {
                return false;
            };
            *tasks = todos
                .iter()
                .enumerate()
                .map(|(index, todo)| {
                    let todo: StreamToolInput = read(todo);
                    AgentTask {
                        id: (index + 1).to_string(),
                        subject: scalar_text(&todo.content),
                        status: serde_json::from_value(todo.status).unwrap_or_default(),
                    }
                })
                .collect();
            bound(tasks);
            true
        }
        TOOL_TASK_CREATE => {
            tasks.push(AgentTask {
                id: tool_use_id.to_string(),
                subject: scalar_text(&fields.subject),
                status: AgentTaskStatus::Pending,
            });
            bound(tasks);
            true
        }
        TOOL_TASK_UPDATE => {
            let task_id = scalar_text(&fields.task_id);
            let Some(position) = tasks.iter().position(|task| task.id == task_id) else {
                return false;
            };
            let status = fields.status.as_str();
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
            if let Some(subject) = fields.subject.as_str() {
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

/// The neutral spelling of a mode Claude Code reported, or the raw text when it is unknown.
pub(crate) fn neutral_mode_name(reported: String) -> String {
    PermissionMode::parse(&reported).map_or(reported, |mode| mode.as_wire_str().to_string())
}

fn system_events(line: StreamLine) -> Vec<AgentEvent> {
    let subtype = line.subtype.as_deref();
    let permission_mode = line.permission_mode.map(neutral_mode_name);
    if subtype == Some(TurnSubtype::Init.as_str()) {
        let offered = [
            &line.slash_commands,
            &line.skills,
            &line.mcp_servers,
            &line.agents,
        ]
        .iter()
        .any(|listed| listed.is_some());
        let started = AgentEvent::SessionStarted {
            provider_session_id: line.session_id,
            model: line.model,
            permission_mode,
            tools: line.tools,
        };
        if !offered {
            return vec![started];
        }
        let listed = |value: Option<Value>| value.unwrap_or_else(|| json!([]));
        return vec![
            AgentEvent::Capabilities {
                slash_commands: listed(line.slash_commands),
                skills: listed(line.skills),
                mcp_servers: listed(line.mcp_servers),
                agents: listed(line.agents),
            },
            started,
        ];
    }
    let mut events = vec![AgentEvent::Notice {
        subtype: subtype.unwrap_or(DEFAULT_NOTICE_SUBTYPE).to_string(),
        provider_session_id: line.session_id,
        model: line.model,
        permission_mode,
        tools: line.tools,
    }];
    if subtype == Some(SUBTYPE_COMPACT_BOUNDARY) {
        events.push(AgentEvent::Compacted);
    }
    events
}

/// Wraps the conversation events of a sub-agent message (`parent_tool_use_id` set) under its parent tool use.
fn nest_sub_agent(line: &StreamLine, events: Vec<AgentEvent>) -> Vec<AgentEvent> {
    let Some(parent) = line.parent_tool_use_id.as_str() else {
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
                parent_tool_use_id: parent.to_string(),
                event: Box::new(event),
            },
            other => other,
        })
        .collect()
}

fn context_event(line: &StreamLine) -> Option<AgentEvent> {
    if !line.parent_tool_use_id.is_null() {
        return None;
    }
    let body: StreamMessageBody = read(&line.message);
    let usage: UsageBlock = read(&body.usage?);
    Some(AgentEvent::ContextUsage {
        tokens: usage.input_tokens
            + usage.cache_read_input_tokens
            + usage.cache_creation_input_tokens,
        model: body.model,
        window: None,
    })
}

fn result_event(line: StreamLine) -> AgentEvent {
    AgentEvent::TurnEnded {
        is_error: line.is_error,
        subtype: line.subtype,
        result: line.result,
        cost_usd: line.total_cost_usd,
        usage: line.usage.map(|usage| {
            let usage: UsageBlock = read(&usage);
            TokenUsage {
                input: usage.input_tokens,
                output: usage.output_tokens,
                cache_creation: usage.cache_creation_input_tokens,
                cache_read: usage.cache_read_input_tokens,
            }
        }),
        duration_ms: line.duration_ms,
    }
}

fn rate_limit_events(line: StreamLine) -> Vec<AgentEvent> {
    let Some(info) = line.rate_limit_info else {
        return Vec::new();
    };
    let info: StreamRateLimit = read(&info);
    let windows: StreamRateWindows = read(&info.unified_windows);
    let window = |value: Option<Value>| -> Option<RateLimitWindow> {
        let window: StreamRateWindow = read(&value?);
        Some(RateLimitWindow {
            utilization: window.utilization,
            resets_at: window.resets_at,
        })
    };
    vec![AgentEvent::RateLimit {
        status: info
            .status
            .unwrap_or_else(|| UNKNOWN_RATE_LIMIT_STATUS.to_string()),
        is_using_overage: info.is_using_overage,
        five_hour: window(windows.five_hour),
        seven_day: window(windows.seven_day),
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

    fn control_request_events(&mut self, raw: &Value, line: StreamLine) -> Vec<AgentEvent> {
        let mut events = vec![AgentEvent::Raw(raw.clone())];
        let request: StreamControlRequest = read(&line.request);
        if request.subtype != Some(ControlSubtype::CanUseTool) {
            return events;
        }
        let id = line.request_id;
        let tool = request.tool_name;
        let input = request.input;
        if tool != ASK_USER_QUESTION_TOOL {
            events.push(AgentEvent::PermissionRequest { id, tool, input });
            return events;
        }
        let questions = read::<StreamToolInput>(&input)
            .questions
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
            Ok(message) => self.events_for_value(&message),
            Err(_) => vec![AgentEvent::Log {
                line: line.to_string(),
            }],
        }
    }

    /// Events of one already parsed message.
    pub fn events_for_value(&mut self, message: &Value) -> Vec<AgentEvent> {
        if let Value::String(line) = message {
            return vec![AgentEvent::Log { line: line.clone() }];
        }
        let line: StreamLine = read(message);
        match line.kind {
            Some(StreamMessageType::System) => system_events(line),
            Some(StreamMessageType::Assistant) => {
                let events = self.assistant_events(&line);
                nest_sub_agent(&line, events)
            }
            Some(StreamMessageType::User) => {
                let events = self.user_events(&line);
                nest_sub_agent(&line, events)
            }
            Some(StreamMessageType::Result) => {
                lock(&self.questions).clear();
                vec![result_event(line)]
            }
            Some(StreamMessageType::RateLimitEvent) => rate_limit_events(line),
            Some(StreamMessageType::ControlRequest) => self.control_request_events(message, line),
            _ => vec![AgentEvent::Raw(message.clone())],
        }
    }

    fn assistant_events(&mut self, line: &StreamLine) -> Vec<AgentEvent> {
        let mut events: Vec<AgentEvent> = context_event(line).into_iter().collect();
        for block in content_blocks(line) {
            match block.kind {
                Some(ContentBlockType::Text) if !block.text.is_empty() => {
                    events.push(AgentEvent::Text { text: block.text });
                }
                Some(ContentBlockType::Thinking) if !block.thinking.is_empty() => {
                    events.push(AgentEvent::Thinking {
                        text: block.thinking,
                    });
                }
                Some(ContentBlockType::ToolUse) => self.tool_use_events(block, &mut events),
                _ => {}
            }
        }
        events
    }

    fn tool_use_events(&mut self, block: StreamBlock, events: &mut Vec<AgentEvent>) {
        let StreamBlock {
            id, name, input, ..
        } = block;
        if name == ASK_USER_QUESTION_TOOL {
            let questions = read::<StreamToolInput>(&input)
                .questions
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

    fn user_events(&mut self, line: &StreamLine) -> Vec<AgentEvent> {
        let mut events = Vec::new();
        for block in content_blocks(line) {
            if block.kind != Some(ContentBlockType::ToolResult) {
                continue;
            }
            let id = block.tool_use_id;
            let output = block.content;
            let content = output_text(&output);
            events.push(AgentEvent::ToolResult {
                id: id.clone(),
                output,
                is_error: block.is_error,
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
