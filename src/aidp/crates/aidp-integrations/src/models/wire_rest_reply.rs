//! The fields read from the object a REST write answers.

use crate::models::wire_actor::WireActor;
use serde::Deserialize;

/// The fields read from the object a REST write answers.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct WireRestReply {
    #[serde(deserialize_with = "crate::lenient::value")]
    pub id: Option<u64>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub number: Option<u64>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub html_url: Option<String>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub state: Option<String>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub user: Option<WireActor>,
}
