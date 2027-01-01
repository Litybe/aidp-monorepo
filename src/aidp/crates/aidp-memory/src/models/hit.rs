use crate::models::enums::Source;
use serde::{Deserialize, Serialize};

/// A ranked search result.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Hit {
    pub id: String,
    pub source: Source,
    pub path: String,
    pub line_start: u32,
    pub line_end: u32,
    pub title: String,
    pub score: f64,
    pub text: String,
    /// The label of a [`crate::models::enums::Via`].
    pub via: String,
}

impl Hit {
    /// The citation `path:L<start>-L<end>`.
    pub fn citation(&self) -> String {
        format!("{}:L{}-L{}", self.path, self.line_start, self.line_end)
    }
}
