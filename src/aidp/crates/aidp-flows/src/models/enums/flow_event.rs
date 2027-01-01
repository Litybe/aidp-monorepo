use serde::{Deserialize, Serialize};

aidp_util::string_enum! {
    /// Events the gateway publishes on its bus for a run.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    pub enum FlowEvent via as_wire {
        Started = "flow.started",
        StepChanged = "flow.step_changed",
        WaitingYou = "flow.waiting_you",
        Ended = "flow.ended",
    }
}
