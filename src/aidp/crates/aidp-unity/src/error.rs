//! The error of every Unity operation.

use aidp_util::error_kind::{ErrorKind, HasErrorKind};
use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum UnityError {
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("unreadable {}: {reason}", path.display())]
    Unreadable { path: PathBuf, reason: String },
    #[error("cannot start {program}: {source}")]
    Spawn {
        program: String,
        source: std::io::Error,
    },
    #[error("no result after {seconds} s")]
    Timeout { seconds: u64 },
    #[error("unity exited with code {code}")]
    UnexpectedExit { code: i32 },
    #[error("test result file missing: {}", path.display())]
    MissingResult { path: PathBuf },
    #[error("editor bridge error: {message}")]
    Bridge { message: String },
    #[error("git {command} failed: {stderr}")]
    Git { command: String, stderr: String },
    #[error("invalid {name}: {value}")]
    InvalidValue { name: &'static str, value: String },
    #[error("cow operation refused: {reason}")]
    CowRefused { reason: String },
    #[error("cow clone copied instead of cloned ({program}): {detail}")]
    CowCloneCopied { program: String, detail: String },
    #[error("cow clone not verified: {detail}")]
    CowUnverified { detail: String },
    #[error("{program} exited with code {code}: {stderr}")]
    CowCommandFailed {
        program: String,
        code: i32,
        stderr: String,
    },
}

impl HasErrorKind for UnityError {
    fn kind(&self) -> ErrorKind {
        match self {
            UnityError::InvalidValue { .. } => ErrorKind::Invalid,
            UnityError::MissingResult { .. } => ErrorKind::NotFound,
            UnityError::CowRefused { .. } => ErrorKind::Conflict,
            UnityError::Spawn { .. }
            | UnityError::Timeout { .. }
            | UnityError::UnexpectedExit { .. }
            | UnityError::Bridge { .. }
            | UnityError::Git { .. }
            | UnityError::CowCommandFailed { .. } => ErrorKind::Upstream,
            UnityError::Io(_) | UnityError::Unreadable { .. } => ErrorKind::Io,
            UnityError::Json(_)
            | UnityError::CowCloneCopied { .. }
            | UnityError::CowUnverified { .. } => ErrorKind::Internal,
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/error_tests.rs"]
mod tests;
