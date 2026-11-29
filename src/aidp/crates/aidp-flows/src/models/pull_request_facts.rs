use super::{ChangedFile, PolicyAccount};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// What a policy reads about a pull request. `classifiers` holds the answers that exist
/// (the review check of the reviewer to `pass` or `fail`); a missing name has no result.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct PullRequestFacts {
    #[serde(default)]
    pub files: Vec<ChangedFile>,
    #[serde(default)]
    pub diff_lines: u64,
    #[serde(default)]
    pub authors: Vec<PolicyAccount>,
    #[serde(default)]
    pub opened_by: PolicyAccount,
    #[serde(default)]
    pub approved_by: Vec<PolicyAccount>,
    #[serde(default)]
    pub base: String,
    #[serde(default)]
    pub classifiers: BTreeMap<String, String>,
}
