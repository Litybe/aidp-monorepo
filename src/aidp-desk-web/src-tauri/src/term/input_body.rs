use serde::Serialize;

/// Body of `POST /terminals/{id}/input`.
#[derive(Serialize)]
pub(super) struct InputBody {
    pub(super) b64: String,
}
