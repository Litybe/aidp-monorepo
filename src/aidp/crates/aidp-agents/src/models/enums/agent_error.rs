use aidp_util::error_kind::{ErrorKind, HasErrorKind};
use thiserror::Error;

use super::mcp_configuration_error::McpConfigurationError;
use super::provider_origin::ProviderOrigin;
use crate::models::constants::mcp::INVALID_CONFIGURATION;

/// Failures of provider resolution, startup and control.
#[derive(Debug, Error)]
pub enum AgentError {
    #[error("this provider does not support the requested session control")]
    UnsupportedControl,
    #[error("not supported by provider {0}")]
    Unsupported(String),
    #[error("unknown agent provider `{name}` (from {origin})")]
    UnknownProvider {
        name: String,
        origin: ProviderOrigin,
    },
    #[error("agent provider `{provider}` needs `{program}` but it was not found on PATH")]
    BinaryNotFound { provider: String, program: String },
    #[error("{0}")]
    NotFound(String),
    #[error("failed to start agent: {0}")]
    Spawn(String),
    #[error("invalid providers config: {0}")]
    Config(String),
    #[error("invalid providers config: {message}")]
    ConfigField { path: String, message: String },
    #[error("invalid providers config: invalid MCP configuration: {0}")]
    Mcp(McpConfigurationError),
    /// A refused request: a reply no pending question accepts, or input the provider cannot honour.
    #[error("invalid providers config: {0}")]
    InvalidReply(String),
    /// The agent takes no message until its running turn ends: the host keeps it and sends it then.
    #[error("{0}")]
    Busy(String),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

impl AgentError {
    /// What is wrong with a configuration, without the `invalid providers config` prefix.
    pub fn config_message(&self) -> Option<String> {
        match self {
            Self::Config(message) => Some(message.clone()),
            Self::Mcp(error) => Some(format!("{INVALID_CONFIGURATION}: {error}")),
            _ => None,
        }
    }
}

impl HasErrorKind for AgentError {
    fn kind(&self) -> ErrorKind {
        match self {
            Self::NotFound(_) | Self::UnknownProvider { .. } => ErrorKind::NotFound,
            Self::Config(_) | Self::ConfigField { .. } | Self::Mcp(_) => ErrorKind::Config,
            Self::Busy(_) => ErrorKind::Conflict,
            Self::InvalidReply(_) | Self::Unsupported(_) | Self::UnsupportedControl => {
                ErrorKind::Invalid
            }
            Self::Spawn(_) | Self::BinaryNotFound { .. } => ErrorKind::Upstream,
            Self::Io(_) => ErrorKind::Io,
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/agent_error_tests.rs"]
mod tests;
