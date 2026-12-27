use serde::{Deserialize, Serialize};

/// Result of loading one graph file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GraphImportReport {
    pub source_kind: String,
    pub nodes: usize,
    pub edges: usize,
    pub files: usize,
}
