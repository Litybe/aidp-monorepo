//! Why a stored run cannot be read or written.

use aidp_util::error_kind::{ErrorKind, HasErrorKind};

#[derive(Debug, thiserror::Error)]
pub enum RunError {
    #[error("not found: {0}")]
    NotFound(String),
    #[error("conflict: {0}")]
    Conflict(String),
    #[error("unreadable stored run {run_id}: {cause}")]
    Unreadable { run_id: String, cause: String },
}

impl HasErrorKind for RunError {
    fn kind(&self) -> ErrorKind {
        match self {
            RunError::NotFound(_) => ErrorKind::NotFound,
            RunError::Conflict(_) => ErrorKind::Conflict,
            RunError::Unreadable { .. } => ErrorKind::Internal,
        }
    }
}
