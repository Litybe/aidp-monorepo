use serde::Serialize;

use super::acp_outcome::AcpOutcome;

#[derive(Debug, Serialize)]
pub struct AcpOutcomeResult {
    pub outcome: AcpOutcome,
}
