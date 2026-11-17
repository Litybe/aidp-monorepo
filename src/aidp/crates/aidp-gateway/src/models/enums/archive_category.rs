use serde::{Deserialize, Serialize};

/// A group of legacy files the archive moves together, and the importer that must have run first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ArchiveCategory {
    Todo,
    Runs,
    Flows,
    Sessions,
    GeneratedNotes,
    Indexes,
    Dispatcher,
}

impl ArchiveCategory {
    /// Every category, in the order the report lists them.
    pub const ALL: [ArchiveCategory; 7] = [
        ArchiveCategory::Todo,
        ArchiveCategory::Runs,
        ArchiveCategory::Flows,
        ArchiveCategory::Sessions,
        ArchiveCategory::GeneratedNotes,
        ArchiveCategory::Indexes,
        ArchiveCategory::Dispatcher,
    ];

    /// The wire and display name.
    pub fn as_str(self) -> &'static str {
        match self {
            ArchiveCategory::Todo => "todo",
            ArchiveCategory::Runs => "runs",
            ArchiveCategory::Flows => "flows",
            ArchiveCategory::Sessions => "sessions",
            ArchiveCategory::GeneratedNotes => "generated-notes",
            ArchiveCategory::Indexes => "indexes",
            ArchiveCategory::Dispatcher => "dispatcher",
        }
    }
}
