use super::PolicyVerdict;
use crate::models::enums::PolicyCondition;

/// One entry of a rule's `override` list: the first one whose condition holds applies.
#[derive(Debug, Clone, PartialEq)]
pub struct PolicyOverride {
    pub condition: PolicyCondition,
    pub verdict: Option<PolicyVerdict>,
}
