use serde::{Deserialize, Serialize};

aidp_util::string_enum! {
    /// The closed set of `kind` values a session event carries, written by
    /// the gateway's session layer and read back by its transcript renderer.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    pub enum SessionEventKind {
        WorkflowProgress = "workflow_progress",
        System = "system",
        Text = "text",
        Thinking = "thinking",
        Question = "question",
        ToolUse = "tool_use",
        ToolResult = "tool_result",
        TurnEnd = "turn_end",
        Raw = "raw",
        Log = "log",
        Error = "error",
        UserReply = "user_reply",
        UserMessage = "user_message",
    }
}
