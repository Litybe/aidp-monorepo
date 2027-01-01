/// What `GET /sessions/:id/diff` compares, named by its `scope` query.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiffScope {
    /// The worktree against the start of the session: an absent or unknown scope.
    Uncommitted,
    /// Since the base branch.
    Branch,
    /// `HEAD~1..HEAD`.
    Last,
}

impl DiffScope {
    pub fn from_query(scope: &str) -> Self {
        match scope {
            "branch" => DiffScope::Branch,
            "last" => DiffScope::Last,
            _ => DiffScope::Uncommitted,
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/diff_scope_tests.rs"]
mod tests;
