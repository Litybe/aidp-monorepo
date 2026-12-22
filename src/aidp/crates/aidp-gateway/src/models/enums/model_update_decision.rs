use serde::{Deserialize, Serialize};

/// User decision posted on a model update proposal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelUpdateDecision {
    Apply,
    Ignore,
}
