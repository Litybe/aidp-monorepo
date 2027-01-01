use aidp_core::models::enums::{ErrorKind, HasErrorKind};

use crate::models::constants::mcp_configuration::{INVALID_ID, UNKNOWN_REFERENCE};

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
