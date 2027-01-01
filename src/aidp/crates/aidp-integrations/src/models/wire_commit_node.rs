//! An entry of the commits of a pull request.

use crate::models::wire_commit::WireCommit;
use serde::Deserialize;

/// An entry of the commits of a pull request.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct WireCommitNode {
    #[serde(deserialize_with = "crate::lenient::value")]
    pub commit: Option<WireCommit>,
}
