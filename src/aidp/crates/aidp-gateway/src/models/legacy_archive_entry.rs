use crate::models::enums::ArchiveCategory;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// One file or folder the archive moves, with where it goes once applied.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LegacyArchiveEntry {
    pub category: ArchiveCategory,
    pub source: PathBuf,
    pub relative: String,
    pub size: u64,
    pub files: usize,
    pub is_dir: bool,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub destination: Option<PathBuf>,
}
