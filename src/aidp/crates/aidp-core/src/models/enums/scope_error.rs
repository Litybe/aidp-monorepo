//! Why a scope cannot be resolved, or refuses a path.

use aidp_util::error_kind::{ErrorKind, HasErrorKind};

#[derive(Debug, thiserror::Error)]
pub enum ScopeError {
    #[error("scope violation: {0}")]
    Violation(String),
    #[error("not found: {0}")]
    UnknownStage(String),
    /// A mode or glob of the pipeline that cannot be applied.
    #[error("{0}")]
    Invalid(String),
}

impl HasErrorKind for ScopeError {
    fn kind(&self) -> ErrorKind {
        match self {
            ScopeError::Violation(_) => ErrorKind::Unauthorized,
            ScopeError::UnknownStage(_) => ErrorKind::NotFound,
            ScopeError::Invalid(_) => ErrorKind::Internal,
        }
    }
}
