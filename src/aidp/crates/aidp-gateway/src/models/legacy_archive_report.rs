use crate::models::LegacyArchiveEntry;
use crate::models::LegacyArchiveIssue;
use crate::models::LegacyArchiveTotal;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// The plan of an archive run, and its outcome once applied; also the manifest written to disk.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LegacyArchiveReport {
    pub applied: bool,
    pub force: bool,
    pub vault_root: PathBuf,
    pub state_dir: PathBuf,
    pub created_at: String,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub archive_dir: Option<PathBuf>,
    /// False while an apply has not finished or stopped on an error: the next apply resumes there.
    #[serde(default = "complete_by_default")]
    pub complete: bool,
    pub totals: Vec<LegacyArchiveTotal>,
    pub total_size: u64,
    pub entries: Vec<LegacyArchiveEntry>,
    pub kept: Vec<LegacyArchiveIssue>,
    /// The blockers: each keeps its category from being archived unless `--force`.
    pub blocked: Vec<LegacyArchiveIssue>,
    pub errors: Vec<LegacyArchiveIssue>,
    /// Files moved with their folder that no importer reads (attachments, boards, unknown files).
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub listed: Vec<LegacyArchiveIssue>,
}

fn complete_by_default() -> bool {
    true
}
