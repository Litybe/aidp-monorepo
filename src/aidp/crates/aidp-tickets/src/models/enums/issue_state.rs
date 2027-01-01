use serde::{Deserialize, Serialize};

aidp_util::string_enum! {
    /// The state of a GitHub issue, as `gh` reports it (`OPEN`, `CLOSED`).
    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
    pub enum IssueState {
        #[default]
        Open = "open",
        Closed = "closed",
    }
}

impl IssueState {
    /// Parses a state ignoring case; anything but `closed` reads as open.
    pub fn from_wire(value: &str) -> Self {
        if value
            .trim()
            .eq_ignore_ascii_case(IssueState::Closed.as_str())
        {
            IssueState::Closed
        } else {
            IssueState::Open
        }
    }
}
