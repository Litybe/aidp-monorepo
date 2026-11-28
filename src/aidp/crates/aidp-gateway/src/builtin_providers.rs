//! The providers the gateway ships with and the process runner they spawn through in production.

use std::collections::BTreeMap;
use std::sync::Arc;

use aidp_agents::{AgentProvider, ProvidersConfig};
use aidp_core::process_runner::ProcessRunner;

use crate::claude_provider::{ClaudeCodeProvider, CLAUDE_PROVIDER_ID};
use crate::claude_runner::ClaudeProcessRunner;

/// The built-in providers by id, each running the `program` and `args` its config entry sets.
pub fn builtin_providers(
    runner: Arc<dyn ProcessRunner>,
    config: &ProvidersConfig,
) -> BTreeMap<String, Arc<dyn AgentProvider>> {
    let args = config
        .entries
        .get(CLAUDE_PROVIDER_ID)
        .map(|entry| entry.args.clone())
        .unwrap_or_default();
    let claude =
        ClaudeCodeProvider::new(runner).with_entry(config.program_for(CLAUDE_PROVIDER_ID), args);
    BTreeMap::from([(
        CLAUDE_PROVIDER_ID.to_string(),
        Arc::new(claude) as Arc<dyn AgentProvider>,
    )])
}

/// The runner that spawns real agent processes.
pub fn production_runner() -> Arc<dyn ProcessRunner> {
    Arc::new(ClaudeProcessRunner)
}
