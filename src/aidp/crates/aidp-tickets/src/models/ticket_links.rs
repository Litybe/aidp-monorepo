use serde::{Deserialize, Serialize};

/// Local links of a ticket, by key: its parent and the tickets it waits for.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct TicketLinks {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub blocked_by: Vec<String>,
}

impl TicketLinks {
    /// True when no link is set (the field is then left out of the stored ticket).
    pub fn is_empty(&self) -> bool {
        self.parent.is_none() && self.blocked_by.is_empty()
    }
}
