use serde::{Deserialize, Serialize};

/// What a rule lets the AI reviewer do on the files it covers, least strict first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AiReviewVerdict {
    Approves,
    #[default]
    Comments,
    Blocks,
}

impl AiReviewVerdict {
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "approves" => Some(Self::Approves),
            "comments" => Some(Self::Comments),
            "blocks" => Some(Self::Blocks),
            _ => None,
        }
    }
}
