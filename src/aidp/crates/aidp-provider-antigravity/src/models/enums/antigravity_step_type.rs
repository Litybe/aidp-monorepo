use serde::Deserialize;

/// The `step_type` of a `step_update` event; a type aidp does not use is `Other`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AntigravityStepType {
    AgentResponse,
    Tool,
    #[serde(other)]
    Other,
}
