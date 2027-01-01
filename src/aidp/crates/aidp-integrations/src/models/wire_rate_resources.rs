//! The quotas the gateway shows.

use crate::models::wire_rate_bucket::WireRateBucket;
use serde::Deserialize;

/// The quotas the gateway shows.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct WireRateResources {
    #[serde(deserialize_with = "crate::lenient::value")]
    pub graphql: Option<WireRateBucket>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub core: Option<WireRateBucket>,
}
