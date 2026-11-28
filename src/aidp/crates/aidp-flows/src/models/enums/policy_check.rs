use serde::{Deserialize, Serialize};

/// Outcome of the policy check on a pull request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PolicyCheck {
    /// Nothing in the policy holds the merge back.
    Pass,
    /// A seat is still empty: a person has to approve.
    Waiting,
    /// A rule blocks, or a condition could not be answered.
    Fail,
}
