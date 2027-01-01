use serde::{Deserialize, Serialize};

aidp_util::string_enum! {
    /// A pull request event worth the viewer's attention.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    pub enum AttentionSignalKind {
        NewComment = "new_comment",
        ChangesRequested = "changes_requested",
        Conflict = "conflict",
        Mergeable = "mergeable",
        ReviewRequested = "review_requested",
    }
}
