//! Why a composite pipeline cannot be expanded.

use aidp_util::error_kind::{ErrorKind, HasErrorKind};

#[derive(Debug, thiserror::Error)]
pub enum ComposeError {
    #[error("{label}")]
    Child {
        label: String,
        #[source]
        source: anyhow::Error,
    },
    #[error("{0}")]
    Invalid(String),
}

impl HasErrorKind for ComposeError {
    fn kind(&self) -> ErrorKind {
        match self {
            ComposeError::Child { .. } | ComposeError::Invalid(_) => ErrorKind::Invalid,
        }
    }
}
