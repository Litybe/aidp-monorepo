use super::exit_reason::ExitReason;
use crate::models::context_reading::ContextReading;
use crate::models::quota_update::QuotaUpdate;
use crate::models::session_info::SessionInfo;
use crate::models::token_usage::TokenUsage;
use crate::models::turn_report::TurnReport;

/// One provider-neutral event streamed from a running agent.
///
/// `Raw` is an opaque transcript line the engine stores and never reads.
#[derive(Debug, Clone, PartialEq)]
pub enum AgentEvent {
    /// The provider's session began: its id, model and permission mode.
    SessionStarted(SessionInfo),
    /// Any other session announcement, labelled by `subtype`.
    SessionNotice {
        subtype: String,
        info: SessionInfo,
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
    /// The tool use `id` that follows launches a workflow whose result names its run.
    WorkflowToolUse {
        id: String,
    },
    /// The agent asks its owner `questions` through the tool call `id`.
    Question {
        id: String,
        questions: serde_json::Value,
    },
    /// The agent asks the host's permission to ask `questions`; the answer returns on request `id`.
    QuestionPermission {
        id: String,
        questions: serde_json::Value,
    },
    /// The context window fill reported with the assistant message being read.
    ContextUsage(ContextReading),
    /// The assistant message being read is complete.
    MessageEnd,
    /// The provider compacted the conversation.
    ContextCompacted,
    /// Tokens to add to the session total.
    Usage(TokenUsage),
    /// A turn ended.
    TurnEnd(TurnReport),
    /// The provider's rate-limit windows changed.
    RateLimit(QuotaUpdate),
    PermissionRequest {
        id: String,
        tool: String,
        input: serde_json::Value,
    },
    /// A line the provider printed that is not an event.
    Log {
        text: String,
    },
    Raw(serde_json::Value),
    /// The provider failed to deliver input to the agent.
    InputFailed {
        message: String,
    },
    Exited {
        code: Option<i32>,
        reason: ExitReason,
    },
}
