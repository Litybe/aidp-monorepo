use serde::{Deserialize, Serialize};

/// What a pull request does to one file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileChange {
    Added,
    #[default]
    Modified,
    Removed,
}
