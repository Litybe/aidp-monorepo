//! A review thread, as far as its resolution and last comments go.

use crate::models::wire_comment::WireComment;
use crate::models::wire_connection::WireConnection;
use serde::Deserialize;

/// A review thread, as far as its resolution and last comments go.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct WireThread {
    #[serde(deserialize_with = "crate::lenient::value")]
    pub id: Option<String>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub is_resolved: Option<bool>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub comments: Option<WireConnection<WireComment>>,
}
