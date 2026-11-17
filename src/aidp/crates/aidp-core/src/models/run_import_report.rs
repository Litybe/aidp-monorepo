use serde::{Deserialize, Serialize};

/// What the one-time import of a run tree found, kept in `meta`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct RunImportReport {
    pub tree: String,
    pub runs: usize,
    pub with_native_view: usize,
    pub already_present: usize,
    pub unreadable: Vec<RunImportFailure>,
}

/// A legacy file the import could not use.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RunImportFailure {
    pub path: String,
    pub error: String,
}
