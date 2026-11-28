use serde::{Deserialize, Serialize};

/// The lifecycle state of a session, serialized as its lowercase name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SessionStatus {
    /// The session is waiting in the launch queue.
    Queued,
    /// The process is being spawned.
    Starting,
    /// The `claude` process is alive.
    Running,
    /// The agent asked a question and waits for the user.
    #[serde(rename = "waiting_user")]
    WaitingUser,
    /// A cancel was requested; the agent process has not exited yet.
    Cancelling,
    /// The process ended with a zero exit code.
    Done,
    /// The process ended with an error.
    Failed,
    /// A user cancelled the session.
    Cancelled,
    /// The daemon restarted while the session was running.
    Orphaned,
}

impl SessionStatus {
    /// The wire value serde writes for this variant.
    pub const fn as_str(self) -> &'static str {
        match self {
            SessionStatus::Queued => "queued",
            SessionStatus::Starting => "starting",
            SessionStatus::Running => "running",
            SessionStatus::WaitingUser => "waiting_user",
            SessionStatus::Cancelling => "cancelling",
            SessionStatus::Done => "done",
            SessionStatus::Failed => "failed",
            SessionStatus::Cancelled => "cancelled",
            SessionStatus::Orphaned => "orphaned",
        }
    }

    /// True when no live process or queue entry is waiting on the session.
    pub const fn is_final(self) -> bool {
        matches!(
            self,
            SessionStatus::Done
                | SessionStatus::Failed
                | SessionStatus::Cancelled
                | SessionStatus::Orphaned
        )
    }

    /// True when an agent process exists or is being started or stopped.
    pub const fn is_live(self) -> bool {
        matches!(
            self,
            SessionStatus::Starting
                | SessionStatus::Running
                | SessionStatus::WaitingUser
                | SessionStatus::Cancelling
        )
    }

    /// The variant whose wire value is `text`, if any.
    pub fn parse(text: &str) -> Option<Self> {
        [
            SessionStatus::Queued,
            SessionStatus::Starting,
            SessionStatus::Running,
            SessionStatus::WaitingUser,
            SessionStatus::Cancelling,
            SessionStatus::Done,
            SessionStatus::Failed,
            SessionStatus::Cancelled,
            SessionStatus::Orphaned,
        ]
        .into_iter()
        .find(|status| status.as_str() == text)
    }
}
