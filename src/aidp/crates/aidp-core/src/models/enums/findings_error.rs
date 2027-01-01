//! Why a findings document is refused.

use aidp_util::error_kind::{ErrorKind, HasErrorKind};

#[derive(Debug, thiserror::Error)]
pub enum FindingsError {
    #[error("{0}")]
    Invalid(String),
}

impl HasErrorKind for FindingsError {
    fn kind(&self) -> ErrorKind {
        match self {
            FindingsError::Invalid(_) => ErrorKind::Invalid,
        }
    }
}
