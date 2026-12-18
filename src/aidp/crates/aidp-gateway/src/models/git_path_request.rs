use serde::{Deserialize, Serialize};

/// Body of the session `git/stage`, `unstage` and `revert` routes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GitPathRequest {
    pub path: String,
}
