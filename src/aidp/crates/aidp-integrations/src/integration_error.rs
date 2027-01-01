//! Failures of the GitHub integration: the shared [`DomainError`], plus the two cases only this crate
//! has. Callers recover them with `downcast_ref::<IntegrationError>()`.

use aidp_core::domain_error::DomainError;
use aidp_core::tool_client::ToolError;
use aidp_util::error_kind::{ErrorKind, HasErrorKind};

const GH_HTTP_404: &str = "HTTP 404";
const GH_NOT_FOUND: &str = "Not Found";

#[derive(Debug, thiserror::Error)]
pub enum IntegrationError {
    #[error(transparent)]
    Domain(#[from] DomainError),
    /// `gh` answered that the resource does not exist: still an upstream failure to the caller.
    #[error("{0}")]
    Absent(String),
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

    /// `error` as an upstream failure carrying its text.
    pub fn upstream_from(error: impl std::fmt::Display) -> Self {
        Self::upstream(error.to_string())
    }
}

/// True when `gh` reports a 404 status: the only absence a merge policy may accept.
pub(crate) fn gh_says_http_404(message: &str) -> bool {
    message.contains(GH_HTTP_404)
}

/// True when what `gh` printed says the resource does not exist.
fn gh_says_not_found(message: &str) -> bool {
    message.contains(GH_NOT_FOUND) || gh_says_http_404(message)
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
            ToolError::Failed { stderr, .. } if gh_says_not_found(&stderr) => {
                IntegrationError::Absent(stderr)
            }
            ToolError::Failed { stderr, .. } => IntegrationError::upstream(stderr),
        }
    }
}

impl HasErrorKind for IntegrationError {
    fn kind(&self) -> ErrorKind {
        match self {
            IntegrationError::Domain(error) => error.kind(),
            IntegrationError::Absent(_) => ErrorKind::Upstream,
            IntegrationError::BaseConflict(_) => ErrorKind::Conflict,
            IntegrationError::MissingVariable { .. } => ErrorKind::Config,
        }
    }
}
