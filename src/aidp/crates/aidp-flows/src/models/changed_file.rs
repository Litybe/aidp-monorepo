use crate::models::enums::FileChange;
use serde::{Deserialize, Serialize};

/// One file a pull request changes.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ChangedFile {
    pub path: String,
    #[serde(default)]
    pub change: FileChange,
}
