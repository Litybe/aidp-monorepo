/// Why a `git` call gave no output.
#[derive(Debug, thiserror::Error)]
pub enum GitError {
    #[error("{0}")]
    Spawn(#[from] std::io::Error),
    /// Trimmed stderr of a failed run.
    #[error("{0}")]
    Failed(String),
}
