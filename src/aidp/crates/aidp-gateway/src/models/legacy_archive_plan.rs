use crate::models::LegacyArchiveEntry;
use crate::models::LegacyArchiveIssue;

/// What the scan found: what can move, what stays and why, what failed an import.
#[derive(Debug, Default)]
pub struct LegacyArchivePlan {
    pub entries: Vec<LegacyArchiveEntry>,
    pub kept: Vec<LegacyArchiveIssue>,
    pub failures: Vec<LegacyArchiveIssue>,
    pub listed: Vec<LegacyArchiveIssue>,
}
