//! The reply of `createCommitOnBranch`.

use crate::models::wire_commit::WireCommit;
use serde::Deserialize;

/// The reply of `createCommitOnBranch`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct WireCreatedCommit {
    #[serde(deserialize_with = "crate::lenient::value")]
    pub commit: Option<WireCommit>,
}
