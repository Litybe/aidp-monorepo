use std::path::PathBuf;

use super::exit_reason::ExitReason;
use crate::models::agent_task::AgentTask;
use crate::models::rate_limit_window::RateLimitWindow;
use crate::models::token_usage::TokenUsage;

/// One normalized event streamed from a running agent.
#[derive(Debug, Clone, PartialEq)]
pub enum AgentEvent {
    /// The agent session is up: its own session id, model, permission mode and tool names.
    SessionStarted {
        provider_session_id: Option<String>,
        model: Option<String>,
        permission_mode: Option<String>,
        tools: serde_json::Value,
    },
    /// Any other provider status message, carrying the same metadata as the start.
    Notice {
        subtype: String,
        provider_session_id: Option<String>,
        model: Option<String>,
        permission_mode: Option<String>,
        tools: serde_json::Value,
    },
    /// The skills, slash commands, MCP servers and sub-agents the provider offers, sent before `SessionStarted`; each is a JSON array passed through as given.
    Capabilities {
        slash_commands: serde_json::Value,
        skills: serde_json::Value,
        mcp_servers: serde_json::Value,
        agents: serde_json::Value,
    },
    /// An event raised by a sub-agent: `event` nested under the tool use `parent_tool_use_id` that launched it.
    Nested {
        parent_tool_use_id: String,
        event: Box<AgentEvent>,
    },
    Text {
        text: String,
    },
    Thinking {
        text: String,
    },
    ToolUse {
        id: String,
        name: String,
        input: serde_json::Value,
    },
    ToolResult {
        id: String,
        output: serde_json::Value,
        is_error: bool,
    },
    /// The agent asks the user `questions` and waits for the answers.
    Question {
        id: String,
        questions: serde_json::Value,
    },
    /// The same question raised again as a request answerable by `id`; the host attaches it to a pending question or asks it.
    QuestionRequest {
        id: String,
        questions: serde_json::Value,
    },
    /// The agent's whole task list after a change.
    TasksChanged {
        tasks: Vec<AgentTask>,
    },
    /// Tokens held by the context of the main conversation; `window` is the size the provider announces, else `model` sizes it.
    ContextUsage {
        tokens: u64,
        model: Option<String>,
        window: Option<u64>,
    },
    /// The agent compacted its context.
    Compacted,
    /// A pipeline run was launched in the background; its journal lives in `transcript_dir`.
    BackgroundRunStarted {
        run_id: String,
        transcript_dir: PathBuf,
    },
    /// One turn ended, with its outcome, cost and token counters.
    TurnEnded {
        is_error: bool,
        subtype: Option<String>,
        result: String,
        cost_usd: Option<f64>,
        usage: Option<TokenUsage>,
        duration_ms: Option<u64>,
    },
    /// The provider's rate-limit windows.
    RateLimit {
        status: String,
        is_using_overage: bool,
        five_hour: Option<RateLimitWindow>,
        seven_day: Option<RateLimitWindow>,
    },
    PermissionRequest {
        id: String,
        tool: String,
        input: serde_json::Value,
    },
    /// A line of output that is not a structured message.
    Log {
        line: String,
    },
    /// A message the provider does not interpret, kept as is.
    Raw(serde_json::Value),
    Exited {
        code: Option<i32>,
        reason: ExitReason,
    },
}
