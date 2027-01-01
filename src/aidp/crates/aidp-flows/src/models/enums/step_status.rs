use serde::{Deserialize, Serialize};

aidp_util::string_enum! {
    /// Status of one step.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
    #[cfg_attr(feature = "ts", derive(ts_rs::TS))]
    pub enum StepStatus via as_wire {
        #[default]
        Pending = "pending",
        Running = "running",
        WaitingHuman = "waiting_human",
        WaitingExternal = "waiting_external",
        Done = "done",
        Skipped = "skipped",
        Failed = "failed",
        Escalated = "escalated",
    }
}

impl StepStatus {
    /// True for a step that ended badly: failed or escalated.
    pub fn is_failed(self) -> bool {
        matches!(self, StepStatus::Failed | StepStatus::Escalated)
    }
}
