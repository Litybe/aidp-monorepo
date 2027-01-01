use super::{CompareOp, Fact, Quantifier};

/// A parsed `if` of a policy rule or override.
#[derive(Debug, Clone, PartialEq)]
pub enum PolicyCondition {
    Literal(bool),
    Compare {
        quantifier: Option<Quantifier>,
        left: Fact,
        op: CompareOp,
        right: String,
    },
    And(Box<PolicyCondition>, Box<PolicyCondition>),
    Or(Box<PolicyCondition>, Box<PolicyCondition>),
}
