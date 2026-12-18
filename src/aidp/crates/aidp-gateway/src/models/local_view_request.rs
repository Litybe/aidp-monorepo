use serde::Deserialize;

/// Body of `POST /api/local-view`: the absolute path of the file to view.
#[derive(Deserialize)]
pub struct LocalViewRequest {
    pub path: String,
}
