use crate::models::enums::checkout_reason::CheckoutReason;
use serde::Serialize;

/// What `git-checkout` prints; field order is the printed key order.
#[derive(Serialize)]
pub struct CheckoutOutcome<'a> {
    pub base: &'a str,
    pub blocked: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blocked_reason: Option<CheckoutReason>,
    pub branch: &'a str,
    pub created: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub files: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

#[cfg(test)]
#[path = "../../tests/unit/checkout_outcome_tests.rs"]
mod tests;
