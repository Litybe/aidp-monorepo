use crate::models::session_search_facet::SessionSearchFacet;
use serde::{Deserialize, Serialize};

/// Facet counts computed across matching sessions.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SessionSearchFacets {
    pub providers: Vec<SessionSearchFacet>,
    pub projects: Vec<SessionSearchFacet>,
    pub roles: Vec<SessionSearchFacet>,
}
