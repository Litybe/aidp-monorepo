/// The question an agent of a pipeline run is waiting on: its session and a readable summary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingAgentQuestion {
    pub session_id: String,
    pub tool_use_id: String,
    pub summary: String,
}
