use serde::Serialize;

/// Body of `POST /terminals/{id}/resize`.
#[derive(Serialize)]
pub(super) struct ResizeBody {
    pub(super) cols: u16,
    pub(super) rows: u16,
}
