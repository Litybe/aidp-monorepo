use std::collections::{BTreeMap, BTreeSet};

use aidp_util::env;
use serde::{Deserialize, Serialize};

use crate::{models::enums::agent_error::AgentError, McpServerConfig, McpTransport};

use super::constants::mcp::{CONFIGURATION_DEBUG, HTTPS_SCHEME, HTTP_SCHEME};
use super::enums::mcp_configuration_error::McpConfigurationError;

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct McpConfiguration {
    pub servers: Vec<McpServerConfig>,
    #[serde(default)]
    pub environment: BTreeMap<String, String>,
}

impl std::fmt::Debug for McpConfiguration {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(CONFIGURATION_DEBUG)
    }
}

impl McpConfiguration {
    pub fn validate(&self) -> Result<(), AgentError> {
        self.check().map_err(AgentError::Mcp)
    }

    pub fn expand(&self, value: &str) -> Result<String, AgentError> {
        self.expanded(value).map_err(AgentError::Mcp)
    }

    fn check(&self) -> Result<(), McpConfigurationError> {
        let mut names = BTreeSet::new();
        for server in &self.servers {
            let name = &server.name;
            if name.is_empty()
                || !name
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
                || !names.insert(name)
            {
                return Err(McpConfigurationError::ServerName {
                    server: name.clone(),
                });
            }
            let missing = |field| McpConfigurationError::MissingField {
                server: name.clone(),
                field,
            };
            let unexpected = |field| McpConfigurationError::UnexpectedField {
                server: name.clone(),
                field,
            };
            let at = |field: String, value: &str| {
                self.expanded(value)
                    .map_err(|cause| McpConfigurationError::Value {
                        server: name.clone(),
                        field,
                        cause: Box::new(cause),
                    })
            };
            match server.transport {
                McpTransport::Http => {
                    let url = server.url.as_deref().ok_or_else(|| missing("url"))?;
                    let url = at("url".to_string(), url)?;
                    if !(url.starts_with(HTTPS_SCHEME) || url.starts_with(HTTP_SCHEME)) {
                        return Err(McpConfigurationError::UrlScheme {
                            server: name.clone(),
                        });
                    }
                    if server.command.is_some() {
                        return Err(unexpected("command"));
                    }
                    if !server.args.is_empty() {
                        return Err(unexpected("args"));
                    }
                    if !server.env.is_empty() {
                        return Err(unexpected("env"));
                    }
                }
                McpTransport::Stdio => {
                    let command = server.command.as_deref();
                    let command = command.ok_or_else(|| missing("command"))?;
                    if at("command".to_string(), command)?.trim().is_empty() {
                        return Err(McpConfigurationError::EmptyCommand {
                            server: name.clone(),
                        });
                    }
                    if server.url.is_some() {
                        return Err(unexpected("url"));
                    }
                    if !server.headers.is_empty() {
                        return Err(unexpected("headers"));
                    }
                }
            }
            for (key, value) in &server.headers {
                at(format!("headers.{key}"), value)?;
            }
            for (key, value) in &server.env {
                at(format!("env.{key}"), value)?;
            }
            for (index, value) in server.args.iter().enumerate() {
                at(format!("args[{index}]"), value)?;
            }
        }
        Ok(())
    }

    fn expanded(&self, value: &str) -> Result<String, McpConfigurationError> {
        if env::has_unclosed_reference(value) {
            return Err(McpConfigurationError::UnclosedReference);
        }
        env::expand(value, &|name| self.environment.get(name).cloned()).map_err(|missing| {
            McpConfigurationError::UnknownVariable {
                names: missing.join(", "),
            }
        })
    }
}

#[cfg(test)]
#[path = "../../tests/unit/mcp_configuration_tests.rs"]
mod tests;
