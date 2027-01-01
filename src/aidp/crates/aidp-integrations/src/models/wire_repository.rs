//! A repository node of a GraphQL reply.

use crate::models::wire_connection::WireConnection;
use crate::models::wire_named::WireNamed;
use crate::models::wire_pull_request::WirePullRequest;
use serde::Deserialize;

/// A repository node of a GraphQL reply.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct WireRepository {
    #[serde(deserialize_with = "crate::lenient::value")]
    pub id: Option<String>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub default_branch_ref: Option<WireNamed>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub pull_request: Option<WirePullRequest>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub pull_requests: Option<WireConnection<WirePullRequest>>,
}
