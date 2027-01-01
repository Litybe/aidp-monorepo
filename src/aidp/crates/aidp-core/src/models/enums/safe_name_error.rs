//! Why a value cannot be used as a single path component.

use aidp_util::error_kind::{ErrorKind, HasErrorKind};

#[derive(Debug, thiserror::Error)]
pub enum SafeNameError {
    #[error("{0}")]
    Invalid(String),
}

impl HasErrorKind for SafeNameError {
    fn kind(&self) -> ErrorKind {
        match self {
            SafeNameError::Invalid(_) => ErrorKind::Invalid,
        }
    }
}
