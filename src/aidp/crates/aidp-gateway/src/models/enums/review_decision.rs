use crate::models::constants::review_decide::{DECISION_ACCEPT, DECISION_ASK, DECISION_FIX};

/// What the decision table says to do with a finding; the order is the caution: ask beats fix beats accept.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ReviewDecision {
    Accept,
    Fix,
    Ask,
}

impl ReviewDecision {
    /// The value of the `action` output and of a table cell.
    pub const fn as_str(self) -> &'static str {
        match self {
            ReviewDecision::Accept => DECISION_ACCEPT,
            ReviewDecision::Fix => DECISION_FIX,
            ReviewDecision::Ask => DECISION_ASK,
        }
    }

    /// The decision a table cell names, none for any other text.
    pub fn parse(text: &str) -> Option<ReviewDecision> {
        [
            ReviewDecision::Accept,
            ReviewDecision::Fix,
            ReviewDecision::Ask,
        ]
        .into_iter()
        .find(|decision| decision.as_str() == text)
    }
}
