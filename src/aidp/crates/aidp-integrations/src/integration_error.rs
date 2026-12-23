//! Failures of the GitHub integration: the shared [`DomainError`], plus the two cases only this crate
//! has. Callers recover them with `downcast_ref::<IntegrationError>()`.

use aidp_core::models::enums::{ErrorKind, HasErrorKind};
use aidp_core::tool_client::ToolError;
use aidp_core::DomainError;

#[derive(Debug, thiserror::Error)]
pub enum IntegrationError {
    #[error(transparent)]
    Domain(#[from] DomainError),
    /// The pull request conflicts with its base: only a merge of the base resolves it.
    #[error("{0}")]
    BaseConflict(String),
    #[error("environment variable {var} is not set: {remedy}")]
    MissingVariable {
        var: &'static str,
        remedy: &'static str,
    },
}

impl IntegrationError {
    /// `what` does not exist; the message says so.
    pub fn not_found(what: impl std::fmt::Display) -> Self {
        DomainError::NotFound(format!("{what} not found")).into()
    }

    pub fn conflict(message: impl Into<String>) -> Self {
        DomainError::Conflict(message.into()).into()
    }

    pub fn upstream(message: impl Into<String>) -> Self {
        DomainError::Upstream(message.into()).into()
    }
}

impl From<std::io::Error> for IntegrationError {
    fn from(error: std::io::Error) -> Self {
        DomainError::Io(error).into()
    }
}

impl From<ToolError> for IntegrationError {
    fn from(error: ToolError) -> Self {
        match error {
            ToolError::NotStarted { source, .. } => source.into(),
            ToolError::Failed { stderr, .. } => IntegrationError::upstream(stderr),
        }
    }
}

impl HasErrorKind for IntegrationError {
    fn kind(&self) -> ErrorKind {
        match self {
            IntegrationError::Domain(error) => error.kind(),
            IntegrationError::BaseConflict(_) => ErrorKind::Conflict,
            IntegrationError::MissingVariable { .. } => ErrorKind::Config,
        }
    }
}
