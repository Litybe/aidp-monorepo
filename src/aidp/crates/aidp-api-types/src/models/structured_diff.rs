use crate::models::diff_alert::DiffAlert;
use crate::models::diff_file::DiffFile;
use serde::{Deserialize, Serialize};

/// Structured diff of a pull request or session branch.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct StructuredDiff {
    pub title: Option<String>,
    pub branch: Option<String>,
    pub base_branch: Option<String>,
    pub repo: Option<String>,
    pub number: Option<u32>,
    pub head_sha: Option<String>,
    pub state: Option<String>,
    pub commit_sha: Option<String>,
    pub commit_message: Option<String>,
    pub insertions: u32,
    pub deletions: u32,
    pub has_more: bool,
    pub files: Vec<DiffFile>,
    #[serde(default)]
    pub alerts: Vec<DiffAlert>,
}
