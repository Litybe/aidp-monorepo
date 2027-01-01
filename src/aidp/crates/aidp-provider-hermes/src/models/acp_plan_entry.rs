use aidp_agents::AgentTaskStatus;
use serde::Deserialize;

/// One task of a `plan` update.
#[derive(Debug, Default, Deserialize)]
pub struct AcpPlanEntry {
    #[serde(default, deserialize_with = "crate::lenient::field")]
    pub content: Option<String>,
    #[serde(default, deserialize_with = "crate::lenient::field")]
    pub status: AgentTaskStatus,
}
