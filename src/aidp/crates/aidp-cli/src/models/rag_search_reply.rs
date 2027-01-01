use aidp_memory::models::hit_view::HitView;
use serde::Deserialize;

/// The hits of a search; `fallback` is set when the daemon did not answer and the local index did.
#[derive(Deserialize)]
pub struct RagSearchReply {
    pub hits: Vec<HitView>,
    #[serde(skip)]
    pub fallback: bool,
}
