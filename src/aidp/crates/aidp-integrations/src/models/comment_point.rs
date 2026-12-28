use serde::{Deserialize, Serialize};

/// One actionable chunk of a comment, cut by heading or list item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct CommentPoint {
    /// `<commentId>#<index>`; absent until the point is attached to a comment.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub id: Option<String>,
    pub index: usize,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub title: Option<String>,
    pub body: String,
}
