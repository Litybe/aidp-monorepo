use crate::models::enums::ArchiveCategory;
use serde::{Deserialize, Serialize};

/// A file the archive left alone, a failure that blocks a category, or an error while moving.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LegacyArchiveIssue {
    pub category: ArchiveCategory,
    pub path: String,
    pub reason: String,
}
