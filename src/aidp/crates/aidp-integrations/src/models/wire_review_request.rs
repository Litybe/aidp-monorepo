//! A reviewer asked for a review.

use crate::models::wire_actor::WireActor;
use serde::Deserialize;

/// A reviewer asked for a review.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct WireReviewRequest {
    #[serde(deserialize_with = "crate::lenient::value")]
    pub requested_reviewer: Option<WireActor>,
}
