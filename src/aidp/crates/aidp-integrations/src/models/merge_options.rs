use crate::models::enums::branch_fate::BranchFate;
use crate::models::enums::check_policy::CheckPolicy;

/// The choices of one merge; both are irreversible.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MergeOptions {
    pub branch: BranchFate,
    pub checks: CheckPolicy,
}
