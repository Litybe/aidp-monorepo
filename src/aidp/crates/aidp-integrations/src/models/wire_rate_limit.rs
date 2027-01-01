//! The reply of `gh api rate_limit`.

use crate::models::wire_rate_resources::WireRateResources;
use serde::Deserialize;

/// The reply of `gh api rate_limit`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct WireRateLimit {
    #[serde(deserialize_with = "crate::lenient::value")]
    pub resources: Option<WireRateResources>,
}
