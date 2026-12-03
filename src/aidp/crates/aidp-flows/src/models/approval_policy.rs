use super::{AiReviewer, PolicyRule};
use crate::models::enums::PolicyMode;
use std::collections::BTreeMap;

/// A parsed approvals policy file.
#[derive(Debug, Clone, PartialEq)]
pub struct ApprovalPolicy {
    pub mode: PolicyMode,
    pub rules: Vec<PolicyRule>,
    pub reviewer: AiReviewer,
    /// The `decisions` table: `<category>.<severity>` to `fix`, `ask` or `accept`; empty when absent.
    pub decisions: BTreeMap<String, String>,
}
