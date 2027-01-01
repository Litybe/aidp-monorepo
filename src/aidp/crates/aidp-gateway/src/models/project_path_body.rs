use serde::Serialize;

/// Body of `POST /api/projects`.
#[derive(Debug, Serialize)]
pub struct ProjectPathBody {
    pub path: String,
}
