use super::{PolicyOverride, PolicyVerdict};
use crate::models::enums::{PolicyCondition, PolicyMode};

/// One rule of a policy, with its mode resolved against the file's.
#[derive(Debug, Clone, PartialEq)]
pub struct PolicyRule {
    pub purpose: String,
    pub paths: Vec<String>,
    pub condition: PolicyCondition,
    pub verdict: Option<PolicyVerdict>,
    pub overrides: Vec<PolicyOverride>,
    pub mode: PolicyMode,
}
