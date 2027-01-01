use std::collections::BTreeMap;

use aidp_agents::{
    models::{enums::agent_error::AgentError, mcp_configuration::McpConfiguration},
    McpTransport,
};

use crate::models::constants::mcp::*;
use crate::models::mcp_provider_server::McpProviderServer;

/// `first_index` numbers the variables after those of the previous `--mcp-config` of the launch.
pub(crate) fn claude_configuration(
    configuration: &McpConfiguration,
    first_index: usize,
) -> Result<(String, BTreeMap<String, String>), AgentError> {
    let mut servers = servers(configuration)?;
    let mut environment = BTreeMap::new();
    let mut index = first_index;
    let mut substitute = |value: &mut String| {
        let name = format!("{CLAUDE_VALUE_PREFIX}{index}");
        index += 1;
        environment.insert(name.clone(), std::mem::take(value));
        *value = format!("${{{name}}}");
    };
    for server in servers.values_mut() {
        for value in server
            .url
            .iter_mut()
            .chain(server.command.iter_mut())
            .chain(server.args.iter_mut())
            .chain(server.headers.values_mut())
            .chain(server.env.values_mut())
        {
            substitute(value);
        }
    }
    let json = serde_json::to_string(
        &crate::models::claude_mcp_configuration::ClaudeMcpConfiguration { servers },
    )
    .map_err(|error| AgentError::Config(format!("{CONFIGURATION_ERROR}: {error}")))?;
    Ok((json, environment))
}

pub(crate) fn drain_stderr(
    child: &mut dyn aidp_core::process_runner::SpawnedChild,
    confidential: bool,
    secrets: Vec<String>,
) {
    if let Some(mut stderr) = child.take_stderr() {
        std::thread::spawn(move || {
            if confidential {
                let _ = std::io::copy(&mut stderr, &mut std::io::sink());
            } else {
                aidp_core::process_runner::for_each_line(stderr, |line| {
                    if !line.trim().is_empty() {
                        let line = aidp_agents::redact::redact_text(&secrets, line);
                        tracing::info!(line = %line, "{PROVIDER_STDERR}");
                    }
                    std::ops::ControlFlow::Continue(())
                });
            }
        });
    }
}

pub(crate) fn servers(
    configuration: &McpConfiguration,
) -> Result<BTreeMap<String, McpProviderServer>, AgentError> {
    configuration.validate()?;
    configuration
        .servers
        .iter()
        .map(|server| {
            Ok((
                server.name.clone(),
                McpProviderServer {
                    transport: (server.transport == McpTransport::Http).then_some(HTTP),
                    url: server
                        .url
                        .as_deref()
                        .map(|value| configuration.expand(value))
                        .transpose()?,
                    command: server
                        .command
                        .as_deref()
                        .map(|value| configuration.expand(value))
                        .transpose()?,
                    args: server
                        .args
                        .iter()
                        .map(|value| configuration.expand(value))
                        .collect::<Result<_, _>>()?,
                    headers: expand_map(configuration, &server.headers)?,
                    env: expand_map(configuration, &server.env)?,
                },
            ))
        })
        .collect()
}

fn expand_map(
    configuration: &McpConfiguration,
    values: &BTreeMap<String, String>,
) -> Result<BTreeMap<String, String>, AgentError> {
    values
        .iter()
        .map(|(name, value)| Ok((name.clone(), configuration.expand(value)?)))
        .collect()
}

#[cfg(test)]
#[path = "../tests/unit/mcp_provider_tests.rs"]
mod tests;
