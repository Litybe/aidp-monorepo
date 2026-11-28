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

impl SessionEvent {
    /// The serde tag of the event, as journaled.
    pub fn tag(self) -> &'static str {
        match self {
            SessionEvent::Launch => "launch",
            SessionEvent::Started => "started",
            SessionEvent::QuestionAsked => "question_asked",
            SessionEvent::QuestionAnswered => "question_answered",
            SessionEvent::RateLimited => "rate_limited",
            SessionEvent::RateLimitCleared => "rate_limit_cleared",
            SessionEvent::Exited { .. } => "exited",
            SessionEvent::Cancel => "cancel",
            SessionEvent::DaemonRestarted { .. } => "daemon_restarted",
        }
    }
}
