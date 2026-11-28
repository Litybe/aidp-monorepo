use super::{AiReviewer, PolicyRule};
use crate::models::enums::PolicyMode;

/// A parsed approvals policy file.
#[derive(Debug, Clone, PartialEq)]
pub struct ApprovalPolicy {
    pub mode: PolicyMode,
    pub rules: Vec<PolicyRule>,
    pub reviewer: AiReviewer,
}
