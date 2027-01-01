use aidp_util::error_kind::{ErrorKind, HasErrorKind};

use aidp_gateway_base::models::enums::store_error::StoreError;

/// Why a project path was not changed.
#[derive(Debug, thiserror::Error)]
pub enum ProjectPathError {
    /// The asked path cannot be used; the text says why.
    #[error("{0}")]
    Refused(String),
    #[error(transparent)]
    Store(#[from] StoreError),
}

impl HasErrorKind for ProjectPathError {
    fn kind(&self) -> ErrorKind {
        match self {
            ProjectPathError::Refused(_) => ErrorKind::Invalid,
            ProjectPathError::Store(error) => error.kind(),
        }
    }
}
