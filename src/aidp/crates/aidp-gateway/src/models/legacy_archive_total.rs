use crate::models::enums::ArchiveCategory;
use serde::{Deserialize, Serialize};

/// Entries, files and bytes of one category.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LegacyArchiveTotal {
    pub category: ArchiveCategory,
    pub entries: usize,
    pub files: usize,
    pub size: u64,
}
