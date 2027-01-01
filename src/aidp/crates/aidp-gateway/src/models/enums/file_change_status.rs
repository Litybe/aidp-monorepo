use serde::{Deserialize, Serialize};

aidp_util::string_enum! {
    /// The letter `git diff --name-status --no-renames` gives a changed file.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    pub enum FileChangeStatus {
        Modified = "M",
        Added = "A",
        Deleted = "D",
        TypeChanged = "T",
    }
}
