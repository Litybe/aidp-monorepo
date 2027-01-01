use std::path::Path;

/// The directory a plan task writes in: the ticket worktree its peers share, or one of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskTree<'a> {
    Shared(&'a Path),
    Isolated(&'a Path),
}
