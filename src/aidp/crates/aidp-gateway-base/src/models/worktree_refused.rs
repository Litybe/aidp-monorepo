/// A worktree launch refused before any session was created.
#[derive(Debug, thiserror::Error)]
#[error("{detail}")]
pub struct WorktreeRefused {
    /// Stable machine-read value, the slug of the underlying worktree error.
    pub slug: &'static str,
    pub detail: String,
}

impl aidp_util::error_kind::HasErrorKind for WorktreeRefused {
    fn kind(&self) -> aidp_util::error_kind::ErrorKind {
        aidp_util::error_kind::ErrorKind::Conflict
    }
}
