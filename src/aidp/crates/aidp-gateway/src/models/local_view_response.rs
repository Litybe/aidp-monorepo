use serde::Serialize;

/// Answer of `POST /api/local-view`: the daemon-relative URL of the view.
#[derive(Serialize)]
pub struct LocalViewResponse {
    pub url: String,
}
