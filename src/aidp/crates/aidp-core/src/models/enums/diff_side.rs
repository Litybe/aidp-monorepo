use serde::{Deserialize, Serialize};

aidp_util::string_enum! {
    /// Side of a diff a finding or an inline comment is anchored to.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    pub enum DiffSide {
        Left = "LEFT",
        Right = "RIGHT",
    }
}
