use serde::{Deserialize, Serialize};

aidp_util::string_enum! {
    /// The state of a pull request attached to a ticket.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    pub enum PrState {
        Merged = "merged",
        Closed = "closed",
        Open = "open",
    }
}

impl PrState {
    /// Parses a PR state, ignoring case; `None` for an unknown value.
    pub fn from_wire(value: &str) -> Option<Self> {
        Self::from_label(&value.to_ascii_lowercase())
    }
}
