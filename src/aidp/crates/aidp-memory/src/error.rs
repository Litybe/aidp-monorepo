use aidp_core::models::enums::{ErrorKind, HasErrorKind};
use aidp_state::migration_error::MigrationError;
use aidp_util::unknown_variant::UnknownVariant;
use thiserror::Error;

/// Typed failures of the memory crate, recovered by the CLI through `downcast_ref`.
#[derive(Debug, Error)]
pub enum MemoryError {
    #[error("{0}")]
    NotFound(String),
    #[error("{0}")]
    Conflict(String),
    #[error("{0}")]
    Invalid(String),
    #[error(transparent)]
    UnknownVariant(#[from] UnknownVariant),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error("memory database: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("{0}")]
    Json(#[from] serde_json::Error),
    #[error("embedding model: {0}")]
    Embedding(String),
}

/// Result of every fallible call of this crate.
pub type Result<T> = std::result::Result<T, MemoryError>;

impl From<MigrationError> for MemoryError {
    fn from(error: MigrationError) -> Self {
        match error {
            MigrationError::Newer { current, known } => MemoryError::Conflict(format!(
                "the memory database is at schema version {current} but this binary knows {known}: upgrade aidp"
            )),
            MigrationError::Script { source, .. } | MigrationError::Database(source) => {
                MemoryError::Database(source)
            }
        }
    }
}

impl HasErrorKind for MemoryError {
    fn kind(&self) -> ErrorKind {
        match self {
            MemoryError::NotFound(_) => ErrorKind::NotFound,
            MemoryError::Conflict(_) => ErrorKind::Conflict,
            MemoryError::Invalid(_) | MemoryError::UnknownVariant(_) => ErrorKind::Config,
            MemoryError::Io(_)
            | MemoryError::Database(_)
            | MemoryError::Json(_)
            | MemoryError::Embedding(_) => ErrorKind::Io,
        }
    }
}
