//! One quota of `gh api rate_limit`.

use serde::Deserialize;

/// One quota of `gh api rate_limit`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct WireRateBucket {
    #[serde(deserialize_with = "crate::lenient::value")]
    pub limit: Option<u64>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub remaining: Option<u64>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub used: Option<u64>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub reset: Option<u64>,
}
