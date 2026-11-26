use super::{RuleOutcome, SeatOutcome};
use crate::models::enums::{PolicyCheck, PolicyMode};
use serde::{Deserialize, Serialize};

/// What a policy decides on a pull request. `auto_merge` is the only field that authorizes a
/// merge without a person; `claude_approves` is what an enforced policy would decide.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PolicyDecision {
    pub mode: PolicyMode,
    pub check: PolicyCheck,
    pub claude_approves: bool,
    pub auto_merge: bool,
    pub title: String,
    pub rules: Vec<RuleOutcome>,
    pub seats: Vec<SeatOutcome>,
    pub uncovered: Vec<String>,
    pub protected: Vec<String>,
}

impl PolicyDecision {
    /// The decision when no policy could be evaluated: nothing is approved and nothing merges.
    pub fn undecided(check: PolicyCheck, title: &str) -> Self {
        Self {
            mode: PolicyMode::default(),
            check,
            claude_approves: false,
            auto_merge: false,
            title: title.to_string(),
            rules: Vec::new(),
            seats: Vec::new(),
            uncovered: Vec::new(),
            protected: Vec::new(),
        }
    }
}
