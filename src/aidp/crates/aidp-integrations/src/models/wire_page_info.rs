//! The paging cursor of a GraphQL connection.

use serde::Deserialize;

/// The paging cursor of a GraphQL connection.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct WirePageInfo {
    #[serde(deserialize_with = "crate::lenient::value")]
    pub has_next_page: Option<bool>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub end_cursor: Option<String>,
}
