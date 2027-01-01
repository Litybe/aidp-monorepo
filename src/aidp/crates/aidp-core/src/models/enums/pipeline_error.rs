//! Why a pipeline cannot be read, or lacks what the caller asked of it.

use aidp_util::error_kind::{ErrorKind, HasErrorKind};
use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum PipelineError {
    #[error("failed to read pipeline {}", path.display())]
    Read {
        path: PathBuf,
        #[source]
        source: anyhow::Error,
    },
    #[error("failed to parse pipeline {}", path.display())]
    Parse {
        path: PathBuf,
        #[source]
        source: anyhow::Error,
    },
    #[error("{0}")]
    UnknownStage(String),
    #[error("{0}")]
    Invalid(String),
}

impl HasErrorKind for PipelineError {
    fn kind(&self) -> ErrorKind {
        match self {
            PipelineError::Read { .. } => ErrorKind::Io,
            PipelineError::UnknownStage(_) => ErrorKind::NotFound,
            PipelineError::Parse { .. } | PipelineError::Invalid(_) => ErrorKind::Invalid,
        }
    }
}
