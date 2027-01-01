use aidp_core::models::enums::{ErrorKind, HasErrorKind};
use std::io;
use std::path::PathBuf;

/// Why a gateway JSON document was not saved.
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    /// The document exists but did not load, so it is never saved over.
    #[error("{} cannot be read and is left untouched: {reason}", path.display())]
    Unreadable { path: PathBuf, reason: String },
    #[error("cannot serialize {}: {source}", path.display())]
    Json {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },
    #[error("cannot write {}: {source}", path.display())]
    Write {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
}

impl HasErrorKind for StoreError {
    fn kind(&self) -> ErrorKind {
        match self {
            StoreError::Unreadable { .. } | StoreError::Write { .. } => ErrorKind::Io,
            StoreError::Json { .. } => ErrorKind::Internal,
        }
    }
}
