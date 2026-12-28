use serde::{Deserialize, Serialize};

/// Where a global PR comment comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum CommentKind {
    Conversation,
    Review,
}
