//! The failure a command or a route can classify, carried inside an `anyhow::Result` and recovered
//! with `downcast_ref::<DomainError>()`. Its [`ErrorKind`] gives the HTTP status and the exit code.

use aidp_util::error_kind::{ErrorKind, HasErrorKind};

/// Message of [`DomainError::ShuttingDown`].
pub const SHUTTING_DOWN_ERROR: &str = "gateway is shutting down";

#[derive(Debug, thiserror::Error)]
pub enum DomainError {
    #[error("{0}")]
    NotFound(String),
    #[error("{0}")]
    Conflict(String),
    #[error("{SHUTTING_DOWN_ERROR}")]
    ShuttingDown,
    #[error("{0}")]
    Unauthorized(String),
    #[error("{0}")]
    Config(String),
    #[error("{0}")]
    Upstream(String),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

impl HasErrorKind for DomainError {
    fn kind(&self) -> ErrorKind {
        match self {
            DomainError::NotFound(_) => ErrorKind::NotFound,
            DomainError::Conflict(_) => ErrorKind::Conflict,
            DomainError::ShuttingDown => ErrorKind::ShuttingDown,
            DomainError::Unauthorized(_) => ErrorKind::Unauthorized,
            DomainError::Config(_) => ErrorKind::Config,
            DomainError::Upstream(_) => ErrorKind::Upstream,
            DomainError::Io(_) => ErrorKind::Io,
        }
    }
}
