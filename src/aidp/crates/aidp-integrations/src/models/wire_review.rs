//! One review of a pull request.

use crate::models::wire_actor::WireActor;
use crate::models::wire_commit::WireCommit;
use crate::pr::ReviewState;
use serde::Deserialize;

/// One review of a pull request.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct WireReview {
    #[serde(deserialize_with = "crate::lenient::value")]
    pub database_id: Option<u64>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub author: Option<WireActor>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub state: Option<ReviewState>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub body: Option<String>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub submitted_at: Option<String>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub url: Option<String>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub commit: Option<WireCommit>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub author_can_push_to_repository: Option<bool>,
}
