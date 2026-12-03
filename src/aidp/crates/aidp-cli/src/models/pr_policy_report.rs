use aidp_flows::models::PolicyDecision;
use serde::Serialize;
use std::collections::BTreeMap;

/// Output of `aidp gh pr-policy`: the decision of the policy, flat, with where it was read from.
/// `error` says why a policy file was refused; `auto_merge` is then false.
#[derive(Serialize)]
pub struct PrPolicyReport {
    pub found: bool,
    pub path: Option<String>,
    pub head_sha: String,
    pub error: Option<String>,
    /// The `decisions` table of the policy (`review.decide` reads it); empty when there is none or the file is refused.
    pub decisions: BTreeMap<String, String>,
    #[serde(flatten)]
    pub decision: PolicyDecision,
}
