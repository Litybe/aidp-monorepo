use crate::models::review_thread::ReviewThread;
use serde::{Deserialize, Serialize};

/// The review threads of a pull request; the counts cover the resolved ones too.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReviewThreads {
    pub pr: u64,
    pub repo: String,
    pub threads: Vec<ReviewThread>,
    pub total: usize,
    pub unresolved: usize,
}
