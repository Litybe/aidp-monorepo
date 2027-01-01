use serde::{Deserialize, Serialize};

aidp_util::string_enum! {
    /// Status of a whole run.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    #[cfg_attr(feature = "ts", derive(ts_rs::TS))]
    pub enum FlowStatus via as_wire {
        Running = "running",
        Paused = "paused",
        Pausing = "pausing",
        WaitingHuman = "waiting_human",
        WaitingExternal = "waiting_external",
        Done = "done",
        Failed = "failed",
        Escalated = "escalated",
        Aborted = "aborted",
    }
}

impl FlowStatus {
    /// True while the run advances or waits for someone.
    pub fn is_going(self) -> bool {
        matches!(
            self,
            FlowStatus::Running | FlowStatus::WaitingExternal | FlowStatus::WaitingHuman
        )
    }

    /// True once the run stopped by itself or by decision.
    pub fn is_terminal(self) -> bool {
        matches!(
            self,
            FlowStatus::Done | FlowStatus::Failed | FlowStatus::Escalated | FlowStatus::Aborted
        )
    }
}
