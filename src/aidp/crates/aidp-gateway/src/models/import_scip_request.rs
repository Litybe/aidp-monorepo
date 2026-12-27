use serde::Deserialize;

/// Body of `POST /api/rag/import-scip`; a relative `path` starts at the project folder.
#[derive(Deserialize)]
pub struct ImportScipRequest {
    pub path: String,
}
