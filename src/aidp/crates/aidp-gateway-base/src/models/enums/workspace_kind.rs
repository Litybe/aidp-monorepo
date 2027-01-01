use std::str::FromStr;

use serde::de::value::{Error, StrDeserializer};
use serde::{Deserialize, Serialize};

use crate::models::unknown_workspace_kind::UnknownWorkspaceKind;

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
    type Err = UnknownWorkspaceKind;

    /// Reads through serde, so the CLI accepts the spellings a stored value does, aliases included.
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::deserialize(StrDeserializer::<Error>::new(value))
            .map_err(|_| UnknownWorkspaceKind(value.to_string()))
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/workspace_kind_tests.rs"]
mod workspace_kind_tests;
