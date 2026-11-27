use super::ChangedFile;
use crate::models::enums::FileChange;

/// Counts of changed files, over a whole pull request or over the files one rule matches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FileCounts {
    pub changed: u64,
    pub added: u64,
    pub removed: u64,
}

impl FileCounts {
    pub fn of<'a>(files: impl Iterator<Item = &'a ChangedFile>) -> Self {
        files.fold(Self::default(), |mut counts, file| {
            counts.changed += 1;
            counts.added += u64::from(file.change == FileChange::Added);
            counts.removed += u64::from(file.change == FileChange::Removed);
            counts
        })
    }
}
