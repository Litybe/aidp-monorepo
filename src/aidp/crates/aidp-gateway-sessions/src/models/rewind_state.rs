/// What decides whether a session worktree may be rewound.
#[derive(Debug, Clone, Copy)]
pub struct RewindState {
    pub in_git_repo: bool,
    pub is_worktree: bool,
    pub is_live: bool,
}
