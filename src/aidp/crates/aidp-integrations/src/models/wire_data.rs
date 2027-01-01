//! The `data` object of a GraphQL reply.

use crate::models::wire_actor::WireActor;
use crate::models::wire_created_commit::WireCreatedCommit;
use crate::models::wire_repository::WireRepository;
use serde::Deserialize;

/// The `data` object of a GraphQL reply.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct WireData {
    #[serde(deserialize_with = "crate::lenient::value")]
    pub viewer: Option<WireActor>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub repository: Option<WireRepository>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub create_commit_on_branch: Option<WireCreatedCommit>,
}
