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
    /// The agent finished its turn; the process is alive and waits for a message.
    Idle,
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
            SessionStatus::Idle => "idle",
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
                | SessionStatus::Idle
        )
    }

    /// The stable journal number of this status; never renumber.
    pub const fn code(self) -> u8 {
        match self {
            SessionStatus::Queued => 1,
            SessionStatus::Starting => 2,
            SessionStatus::Running => 3,
            SessionStatus::WaitingUser => 4,
            SessionStatus::Cancelling => 5,
            SessionStatus::Done => 6,
            SessionStatus::Failed => 7,
            SessionStatus::Cancelled => 8,
            SessionStatus::Orphaned => 9,
            SessionStatus::Idle => 10,
        }
    }

    /// The status journaled under `code`, if any.
    pub const fn from_code(code: u8) -> Option<Self> {
        match code {
            1 => Some(SessionStatus::Queued),
            2 => Some(SessionStatus::Starting),
            3 => Some(SessionStatus::Running),
            4 => Some(SessionStatus::WaitingUser),
            5 => Some(SessionStatus::Cancelling),
            6 => Some(SessionStatus::Done),
            7 => Some(SessionStatus::Failed),
            8 => Some(SessionStatus::Cancelled),
            9 => Some(SessionStatus::Orphaned),
            10 => Some(SessionStatus::Idle),
            _ => None,
        }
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
            SessionStatus::Idle,
        ]
        .into_iter()
        .find(|status| status.as_str() == text)
    }
}
