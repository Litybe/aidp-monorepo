use aidp_core::models::enums::{ErrorKind, HasErrorKind};

/// A session failure that code decides on.
#[derive(Debug, thiserror::Error)]
pub enum SessionError {
    /// The queued session was cancelled or deleted while it was being launched.
    #[error("{}", crate::sessions::QUEUED_SESSION_GONE)]
    QueuedSessionGone,
}

impl HasErrorKind for SessionError {
    fn kind(&self) -> ErrorKind {
        ErrorKind::Invalid
    }
}
