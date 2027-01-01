use crate::models::model_chunks::ModelChunks;
use serde::ser::SerializeMap;
use serde::{Serialize, Serializer};
use std::path::PathBuf;

/// State of the embedding model and of the vectors it produced.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelStatus {
    pub model: String,
    pub path: PathBuf,
    /// The model folder holds every file of a Model2Vec model.
    #[serde(rename = "present")]
    pub installed: bool,
    /// Vector size, read from the stored vectors or the model; `None` when unknown.
    pub dim: Option<usize>,
    #[serde(flatten, serialize_with = "flat_counts")]
    pub chunks: ModelChunks,
}

/// The counts under the flat keys `aidp memory model status` has always printed without a daemon.
fn flat_counts<S: Serializer>(chunks: &ModelChunks, serializer: S) -> Result<S::Ok, S::Error> {
    let mut map = serializer.serialize_map(Some(3))?;
    map.serialize_entry("embeddedChunks", &chunks.embedded)?;
    map.serialize_entry("staleChunks", &chunks.stale)?;
    map.serialize_entry("totalChunks", &chunks.total)?;
    map.end()
}
