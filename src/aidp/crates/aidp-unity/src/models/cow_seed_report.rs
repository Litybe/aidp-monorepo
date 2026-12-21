use crate::models::CowGoldenMeta;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Outcome of seeding the shared golden Library cache.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CowSeedReport {
    pub ok: bool,
    pub project: PathBuf,
    pub golden_root: PathBuf,
    pub files_copied: usize,
    pub sampled_files: usize,
    pub max_refcount: u64,
    pub refs_headroom: u64,
    pub meta: CowGoldenMeta,
}
