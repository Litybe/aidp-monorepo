use crate::art_assets::ArtRun;
use serde::Serialize;

/// Reply of `GET /api/art/assets`.
#[derive(Serialize)]
pub struct ArtAssetsPage {
    pub runs: Vec<ArtRun>,
    pub next: Option<String>,
}
