use aidp_flows::models::enums::StepReason;
use aidp_flows::FlowStatus;
use serde::Serialize;

/// The most recent active flow of a ticket, at its current step.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FlowSummary {
    pub flow_key: String,
    pub status: FlowStatus,
    pub phase: Option<String>,
    pub step_id: Option<String>,
    pub iteration: u32,
    pub started_at: Option<String>,
    pub step_reason: Option<StepReason>,
}
