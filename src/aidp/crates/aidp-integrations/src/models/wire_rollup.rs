//! The status check rollup of a commit.

use crate::models::wire_check::WireCheck;
use crate::models::wire_connection::WireConnection;
use crate::pr::StatusContextState;
use serde::Deserialize;

/// The status check rollup of a commit.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct WireRollup {
    #[serde(deserialize_with = "crate::lenient::value")]
    pub state: Option<StatusContextState>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub contexts: Option<WireConnection<WireCheck>>,
}
