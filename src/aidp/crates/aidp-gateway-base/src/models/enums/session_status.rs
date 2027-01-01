use serde::{Deserialize, Serialize};

aidp_util::string_enum! {
    /// The lifecycle state of a session, serialized as its lowercase name.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    pub enum SessionStatus {
        /// The session is waiting in the launch queue.
        Queued = "queued",
        /// The process is being spawned.
        Starting = "starting",
        /// The `claude` process is alive.
        Running = "running",
        /// The agent asked a question and waits for the user.
        WaitingUser = "waiting_user",
        /// A cancel was requested; the agent process has not exited yet.
        Cancelling = "cancelling",
        /// The process ended with a zero exit code.
        Done = "done",
        /// The process ended with an error.
        Failed = "failed",
        /// A user cancelled the session.
        Cancelled = "cancelled",
        /// The daemon restarted while the session was running.
        Orphaned = "orphaned",
        /// The agent finished its turn; the process is alive and waits for a message.
        Idle = "idle",
    }
}

impl SessionStatus {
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
}
