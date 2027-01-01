//! The head commit of a pull request, as `gh pr view --json headRefOid` prints it.

use serde::Deserialize;

/// The head commit of a pull request.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PrHead {
    #[serde(deserialize_with = "crate::lenient::value")]
    pub head_ref_oid: Option<String>,
}
