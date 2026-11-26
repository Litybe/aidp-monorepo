//! What the approvals policy of a pull request is evaluated from.

use aidp_flows::models::PullRequestFacts;

/// `policy` is the text of the policy file of the default branch, `None` when the repository
/// has none; `policy_path` names the file that was read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrPolicyInputs {
    pub facts: PullRequestFacts,
    pub head_sha: String,
    pub policy_path: Option<String>,
    pub policy: Option<String>,
}
