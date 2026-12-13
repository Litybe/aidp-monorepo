use serde::{Deserialize, Serialize};

/// Count bucket for a single search filter facet.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SessionSearchFacet {
    pub key: String,
    pub label: String,
    pub count: u32,
}
