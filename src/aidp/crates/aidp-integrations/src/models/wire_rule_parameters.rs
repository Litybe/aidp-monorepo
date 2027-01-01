//! The parameters of a `pull_request` branch rule.

use serde::Deserialize;

/// The parameters of a `pull_request` branch rule.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct WireRuleParameters {
    #[serde(deserialize_with = "crate::lenient::value")]
    pub required_approving_review_count: Option<u64>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub required_review_thread_resolution: Option<bool>,
}
