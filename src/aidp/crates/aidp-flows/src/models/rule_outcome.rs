use crate::models::enums::ClaudeVerdict;
use serde::{Deserialize, Serialize};

/// What one rule did on a pull request. `note` says why a rule that matched files did not apply.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuleOutcome {
    pub purpose: String,
    pub files: usize,
    pub applied: bool,
    pub claude: Option<ClaudeVerdict>,
    pub note: Option<String>,
}
