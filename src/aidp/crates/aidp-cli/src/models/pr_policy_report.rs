use aidp_flows::models::PolicyDecision;
use serde::Serialize;

/// Output of `aidp gh pr-policy`: the decision of the policy, flat, with where it was read from.
/// `error` says why a policy file was refused; `auto_merge` is then false.
#[derive(Serialize)]
pub struct PrPolicyReport {
    pub found: bool,
    pub path: Option<String>,
    pub head_sha: String,
    pub error: Option<String>,
    #[serde(flatten)]
    pub decision: PolicyDecision,
}
