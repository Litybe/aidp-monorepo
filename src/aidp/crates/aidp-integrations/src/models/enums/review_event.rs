use serde::{Deserialize, Serialize};

aidp_util::string_enum! {
    /// Verdict attached when a review is submitted.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    pub enum ReviewEvent {
        Approve = "APPROVE",
        RequestChanges = "REQUEST_CHANGES",
        Comment = "COMMENT",
    }
}
