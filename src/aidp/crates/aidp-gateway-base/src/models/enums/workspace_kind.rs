use std::str::FromStr;

use serde::{Deserialize, Serialize};

aidp_util::string_enum! {
    /// Whether a session runs in the project checkout, a ticket worktree, a scratch worktree or a free path.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    pub enum WorkspaceKind {
        Project = "project",
        #[serde(alias = "worktree")]
        Ticket = "ticket",
        Scratch = "scratch",
        Path = "path",
        PrWorktree = "prworktree",
    }
}

impl FromStr for WorkspaceKind {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::from_label(value).ok_or_else(|| format!("unknown workspace kind {value:?}"))
    }
}
