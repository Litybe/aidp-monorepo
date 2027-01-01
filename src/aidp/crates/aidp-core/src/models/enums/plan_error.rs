//! Why a task plan cannot be read or scheduled.

use aidp_util::error_kind::{ErrorKind, HasErrorKind};
use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum PlanError {
    #[error("failed to read plan {}", path.display())]
    Read {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("{0}")]
    Invalid(String),
}

impl HasErrorKind for PlanError {
    fn kind(&self) -> ErrorKind {
        match self {
            PlanError::Read { .. } => ErrorKind::Io,
            PlanError::Invalid(_) => ErrorKind::Invalid,
        }
    }
}
