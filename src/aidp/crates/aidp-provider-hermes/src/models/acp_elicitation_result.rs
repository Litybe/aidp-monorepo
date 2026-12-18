use serde::Serialize;

use super::acp_elicitation_answer::AcpElicitationAnswer;

/// The reply to `elicitation/create`: `accept` with content, or `cancel` without.
#[derive(Debug, Serialize)]
pub struct AcpElicitationResult {
    pub action: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content: Option<AcpElicitationAnswer>,
}
