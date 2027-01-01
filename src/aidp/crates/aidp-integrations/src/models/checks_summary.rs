use crate::models::constants::pr_checks::{
    CONCLUSION_FAILURE, CONCLUSION_NONE, CONCLUSION_PENDING, CONCLUSION_SUCCESS,
};
use crate::pr::ChecksVerdict;
use serde::{Serialize, Serializer};
use serde_json::Value;

/// Every check of a pull request, with the ones that failed or still run.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ChecksSummary {
    pub all: Vec<Value>,
    #[serde(serialize_with = "conclusion_text")]
    pub conclusion: ChecksVerdict,
    pub failing: Vec<Value>,
    pub pending: Vec<Value>,
    pub total: usize,
}

/// The `conclusion` words of `aidp gh pr-checks`, which differ from the ones of the PR status.
fn conclusion_text<S: Serializer>(
    verdict: &ChecksVerdict,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(match verdict {
        ChecksVerdict::Passed => CONCLUSION_SUCCESS,
        ChecksVerdict::Failed => CONCLUSION_FAILURE,
        ChecksVerdict::Pending => CONCLUSION_PENDING,
        ChecksVerdict::None => CONCLUSION_NONE,
    })
}
