use serde::{Deserialize, Serialize};

/// Lifecycle state of a native run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum NativeRunStatus {
    Pending,
    Running,
    /// Stopped before a gated stage until a human approves it.
    WaitingGate,
    /// Stopped on a stage that needs a human: retry, skip or cancel.
    Paused,
    Done,
    Failed,
    Cancelled,
}

impl NativeRunStatus {
    /// Wire value, identical to the serialized form.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Running => "running",
            Self::WaitingGate => "waiting_gate",
            Self::Paused => "paused",
            Self::Done => "done",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
        }
    }

    /// True once the run can no longer change without a new run.
    pub const fn is_terminal(self) -> bool {
        matches!(self, Self::Done | Self::Failed | Self::Cancelled)
    }

    /// Every status, in code order.
    pub const ALL: [NativeRunStatus; 7] = [
        Self::Pending,
        Self::Running,
        Self::WaitingGate,
        Self::Paused,
        Self::Done,
        Self::Failed,
        Self::Cancelled,
    ];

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
