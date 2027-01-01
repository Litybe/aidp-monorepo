use aidp_util::error_kind::{ErrorKind, HasErrorKind};

/// Why the session tables gave no answer, as opposed to an empty one.
#[derive(Debug, thiserror::Error)]
pub enum SessionDbError {
    #[error("sessions cannot be read: {0:#}")]
    Read(anyhow::Error),
}

impl HasErrorKind for SessionDbError {
    fn kind(&self) -> ErrorKind {
        ErrorKind::Internal
    }
}
