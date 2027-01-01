/// Why a worktree still holds work that removing it would lose.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DirtyReason {
    #[error("local changes")]
    LocalChanges,
    #[error("commits ahead of origin")]
    CommitsAhead,
    #[error("unpushed commits")]
    UnpushedCommits,
    #[error("{}", crate::worktrees::NO_DEFAULT_BRANCH_MESSAGE)]
    NoDefaultBranch,
    /// Git could not tell, so the work is presumed there.
    #[error("{0}")]
    Git(String),
}
