use aidp_util::error_kind::{ErrorKind, HasErrorKind};

use aidp_gateway_base::models::constants::mcp_configuration::{INVALID_ID, UNKNOWN_REFERENCE};

/// Why an MCP configuration was refused.
#[derive(Debug, thiserror::Error)]
pub enum McpConfigError {
    #[error("{}", INVALID_ID)]
    InvalidId,
    /// A server breaks a rule; the text says which.
    #[error("{0}")]
    InvalidConfiguration(String),
    #[error("{}", UNKNOWN_REFERENCE)]
    UnknownReference,
}

impl HasErrorKind for McpConfigError {
    fn kind(&self) -> ErrorKind {
        ErrorKind::Invalid
    }
}
