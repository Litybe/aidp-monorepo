use serde::Deserialize;

/// Body of `POST /api/rag/import-scip`; `path` is relative to the project folder and stays inside it.
#[derive(Deserialize)]
pub struct ImportScipRequest {
    pub path: String,
}
