use serde::{Deserialize, Serialize};

aidp_util::string_enum! {
    /// State of a run, whoever drives it: the daemon, a workflow or the CLI.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    #[cfg_attr(feature = "ts", derive(ts_rs::TS))]
    pub enum RunStatus {
        Pending = "pending",
        Running = "running",
        /// Stopped before a gated stage until a human approves it.
        WaitingGate = "waiting_gate",
        /// Stopped on a stage that needs a human: retry, skip or cancel.
        Paused = "paused",
        Done = "done",
        Failed = "failed",
        Cancelled = "cancelled",
    }
}

impl RunStatus {
    /// The word stored and shown for a run without a daemon view, as the skill documents it:
    /// `in_progress` and `awaiting_gate` where [`Self::as_str`] says `running` and `waiting_gate`.
    pub const fn skill_word(self) -> &'static str {
        match self {
            Self::Running => "in_progress",
            Self::WaitingGate => "awaiting_gate",
            other => other.as_str(),
        }
    }

    /// True once the run can no longer change without a new run.
    pub const fn is_terminal(self) -> bool {
        matches!(self, Self::Done | Self::Failed | Self::Cancelled)
    }

    /// The stable journal number of this status; never renumber.
    pub const fn code(self) -> u8 {
        match self {
            Self::Pending => 1,
            Self::Running => 2,
            Self::WaitingGate => 3,
            Self::Paused => 4,
            Self::Done => 5,
            Self::Failed => 6,
            Self::Cancelled => 7,
        }
    }

    /// The status journaled under `code`, if any.
    pub fn from_code(code: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|status| status.code() == code)
    }
}
