use serde::{Deserialize, Serialize};

aidp_util::string_enum! {
    /// A group of legacy files the archive moves together, and the importer that must have run first.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
    pub enum ArchiveCategory {
        Todo = "todo",
        Runs = "runs",
        Flows = "flows",
        Sessions = "sessions",
        GeneratedNotes = "generated-notes",
        Indexes = "indexes",
        Dispatcher = "dispatcher",
    }
}
