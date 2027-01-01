//! A commit node; the rollup stays raw for the checks verdict.

use crate::models::wire_actor::WireActor;
use crate::models::wire_connection::WireConnection;
use serde::Deserialize;
use serde_json::Value;

/// A commit node; the rollup stays raw for the checks verdict.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct WireCommit {
    #[serde(deserialize_with = "crate::lenient::value")]
    pub oid: Option<String>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub message_headline: Option<String>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub authored_date: Option<String>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub author: Option<WireActor>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub authors: Option<WireConnection<WireActor>>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub status_check_rollup: Value,
}
