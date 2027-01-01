use aidp_core::models::enums::{ErrorKind, HasErrorKind};

/// A queued launch its caller could not take back: it may still start.
#[derive(Debug, thiserror::Error)]
#[error("queued session `{id}` not withdrawn, it may still start: {cause}")]
pub struct LaunchNotWithdrawn {
    pub id: String,
    pub cause: String,
}

impl HasErrorKind for LaunchNotWithdrawn {
    fn kind(&self) -> ErrorKind {
        ErrorKind::Internal
    }
}
