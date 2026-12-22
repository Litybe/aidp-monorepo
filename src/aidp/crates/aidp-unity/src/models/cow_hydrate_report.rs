use crate::models::enums::CowHydrateAction;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Outcome of hydrating a worktree Library from the golden cache.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CowHydrateReport {
    pub ok: bool,
    pub action: CowHydrateAction,
    pub worktree: PathBuf,
    pub golden_root: PathBuf,
    pub files_copied: usize,
    pub sampled_files: usize,
    pub max_refcount: u64,
    pub refs_headroom: u64,
    pub marker: Option<PathBuf>,
}
