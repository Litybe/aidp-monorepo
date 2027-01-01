//! One GraphQL connection of a GitHub reply.

use crate::models::wire_page_info::WirePageInfo;
use serde::de::DeserializeOwned;
use serde::Deserialize;

/// One GraphQL connection of a GitHub reply.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(
    rename_all = "camelCase",
    default,
    bound = "T: DeserializeOwned + Default"
)]
pub struct WireConnection<T> {
    #[serde(deserialize_with = "crate::lenient::list")]
    pub nodes: Option<Vec<T>>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub page_info: Option<WirePageInfo>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub total_count: Option<u64>,
}

impl<T> WireConnection<T> {
    /// The nodes of a connection that may be absent.
    pub fn items(connection: &Option<Self>) -> &[T] {
        connection
            .as_ref()
            .and_then(|connection| connection.nodes.as_deref())
            .unwrap_or_default()
    }
}
