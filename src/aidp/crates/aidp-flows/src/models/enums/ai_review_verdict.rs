use serde::{Deserialize, Serialize};

aidp_util::string_enum! {
    /// What a rule lets the AI reviewer do on the files it covers, least strict first.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
    pub enum AiReviewVerdict {
        Approves = "approves",
        #[default]
        Comments = "comments",
        Blocks = "blocks",
    }
}
