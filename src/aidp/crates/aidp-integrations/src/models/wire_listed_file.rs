//! One line of the files listing shaped by the policy `jq` filter.

use serde::Deserialize;

/// One line of the files listing shaped by the policy `jq` filter.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct WireListedFile {
    #[serde(deserialize_with = "crate::lenient::value")]
    pub path: Option<String>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub status: Option<String>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub previous: Option<String>,
}
