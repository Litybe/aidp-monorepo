use serde::{Deserialize, Serialize};

/// Inputs of the session machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SessionEvent {
    Launch,
    Started,
    QuestionAsked,
    QuestionAnswered,
    RateLimited,
    RateLimitCleared,
    Exited { success: bool },
    Cancel,
    DaemonRestarted { resumable: bool },
}
