//! A conversation or thread comment.

use crate::models::wire_actor::WireActor;
use serde::Deserialize;

/// A conversation or thread comment.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct WireComment {
    #[serde(deserialize_with = "crate::lenient::value")]
    pub id: Option<String>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub database_id: Option<u64>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub author: Option<WireActor>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub body: Option<String>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub created_at: Option<String>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub url: Option<String>,
}
