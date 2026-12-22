use serde::{Deserialize, Serialize};

/// Metadata persisted in `golden.txt` after a successful seed.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CowGoldenMeta {
    pub commit: Option<String>,
    pub unity_version: Option<String>,
    pub source: Option<String>,
    pub created_at: Option<String>,
    pub files: u64,
    pub bytes: u64,
}
