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
    /// The queue of ticket texts to index cannot be read or cleared.
    #[error("ticket text feed: {cause}")]
    TicketFeed {
        cause: Box<dyn std::error::Error + Send + Sync>,
    },
    /// A document or pattern that does not parse.
    #[error("{context}: {cause}")]
    Malformed {
        context: String,
        cause: Box<dyn std::error::Error + Send + Sync>,
    },
    #[error("embedding model: {context}: {cause}")]
    EmbeddingFailed {
        context: String,
        cause: Box<dyn std::error::Error + Send + Sync>,
    },
    /// A file that exists and cannot be read.
    #[error("{context}: {cause}")]
    Unreadable {
        context: String,
        cause: std::io::Error,
    },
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
            MemoryError::Invalid(_)
            | MemoryError::UnknownVariant(_)
            | MemoryError::Malformed { .. } => ErrorKind::Invalid,
            MemoryError::Io(_)
            | MemoryError::Database(_)
            | MemoryError::Json(_)
            | MemoryError::Embedding(_)
            | MemoryError::EmbeddingFailed { .. }
            | MemoryError::TicketFeed { .. }
            | MemoryError::Unreadable { .. } => ErrorKind::Io,
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/error_tests.rs"]
mod tests;
