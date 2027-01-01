//! One file of the REST pull request files listing.

use serde::Deserialize;

/// One file of the REST pull request files listing.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct WirePrFile {
    #[serde(deserialize_with = "crate::lenient::value")]
    pub filename: Option<String>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub status: Option<String>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub additions: Option<u64>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub deletions: Option<u64>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub patch: Option<String>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub previous_filename: Option<String>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub sha: Option<String>,
}
