use serde::{Deserialize, Serialize};

/// Reply of `POST /api/sessions/:id/git/commit`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GitCommitResponse {
    pub summary: String,
}
