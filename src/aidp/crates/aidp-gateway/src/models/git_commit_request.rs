use serde::{Deserialize, Serialize};

/// Body of `POST /api/sessions/:id/git/commit`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GitCommitRequest {
    pub message: String,
}
