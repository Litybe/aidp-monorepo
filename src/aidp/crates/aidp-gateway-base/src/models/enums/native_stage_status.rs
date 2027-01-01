use serde::{Deserialize, Serialize};

aidp_util::string_enum! {
    /// State of one stage, plan task or shard of a native run.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    #[cfg_attr(feature = "ts", derive(ts_rs::TS))]
    pub enum NativeStageStatus {
        Pending = "pending",
        Running = "running",
        Done = "done",
        Failed = "failed",
        Skipped = "skipped",
        Cancelled = "cancelled",
    }
}

impl NativeStageStatus {
    /// True when the stage needs no further work in this run.
    pub const fn is_settled(self) -> bool {
        matches!(self, Self::Done | Self::Skipped)
    }

    /// The stable journal number of this status; never renumber.
    pub const fn code(self) -> u8 {
        match self {
            Self::Pending => 1,
            Self::Running => 2,
            Self::Done => 3,
            Self::Failed => 4,
            Self::Skipped => 5,
            Self::Cancelled => 6,
        }
    }

    /// The status journaled under `code`, if any.
    pub fn from_code(code: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|status| status.code() == code)
    }
}
