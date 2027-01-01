//! A pull request node; each query fills the fields it selects.

use crate::models::wire_actor::WireActor;
use crate::models::wire_comment::WireComment;
use crate::models::wire_commit_node::WireCommitNode;
use crate::models::wire_connection::WireConnection;
use crate::models::wire_named::WireNamed;
use crate::models::wire_review::WireReview;
use crate::models::wire_review_request::WireReviewRequest;
use crate::models::wire_thread::WireThread;
use serde::Deserialize;
use serde_json::Value;

/// A pull request node; each query fills the fields it selects.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct WirePullRequest {
    #[serde(deserialize_with = "crate::lenient::value")]
    pub number: Option<u64>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub url: Option<String>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub title: Option<String>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub body: Option<String>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub state: Option<String>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub is_draft: Option<bool>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub head_ref_name: Option<String>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub head_ref_oid: Option<String>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub base_ref_name: Option<String>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub mergeable: Option<String>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub merge_state_status: Option<String>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub review_decision: Option<String>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub created_at: Option<String>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub updated_at: Option<String>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub additions: Option<u64>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub deletions: Option<u64>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub author: Option<WireActor>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub latest_opinionated_reviews: Option<WireConnection<WireReview>>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub reviews: Option<WireConnection<WireReview>>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub review_requests: Option<WireConnection<WireReviewRequest>>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub commits: Option<WireConnection<WireCommitNode>>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub review_threads: Option<WireConnection<Value>>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub comments: Option<WireConnection<WireComment>>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub recent_comments: Option<WireConnection<WireComment>>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub recent_threads: Option<WireConnection<WireThread>>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub labels: Option<WireConnection<WireNamed>>,
}
