use crate::models::session_search_facets::SessionSearchFacets;
use crate::models::session_search_group::SessionSearchGroup;
use serde::{Deserialize, Serialize};

/// Reply of `GET /api/sessions/search`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SessionSearchResponse {
    pub query: String,
    pub total_hits: u32,
    pub total_sessions: u32,
    pub scanned_sessions: u32,
    pub truncated: bool,
    pub next_offset: Option<u32>,
    pub groups: Vec<SessionSearchGroup>,
    pub facets: SessionSearchFacets,
}
