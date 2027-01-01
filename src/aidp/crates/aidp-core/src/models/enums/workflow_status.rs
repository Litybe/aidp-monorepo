use crate::models::constants::workflow_result::STATUS_KEY;
use serde::{Deserialize, Serialize};

aidp_util::string_enum! {
    /// Status a Workflow result object reports for one pass of a run.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    pub enum WorkflowStatus {
        Done = "done",
        Paused = "paused",
        AwaitingGate = "awaiting_gate",
        AwaitingPlan = "awaiting_plan",
        AwaitingComposite = "awaiting_composite",
        #[serde(other)]
        Unknown = "unknown",
    }
}

impl WorkflowStatus {
    /// Parses a wire value, mapping anything unrecognised to `Unknown`.
    pub fn parse(raw: &str) -> Self {
        Self::from_label(raw).unwrap_or(Self::Unknown)
    }

    /// Reads the status of a Workflow result object, `None` when it carries none.
    pub fn from_result(result: &serde_json::Value) -> Option<Self> {
        result
            .get(STATUS_KEY)
            .and_then(|v| v.as_str())
            .map(Self::parse)
    }
}
