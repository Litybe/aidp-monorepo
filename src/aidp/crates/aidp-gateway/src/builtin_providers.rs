//! The providers the gateway ships with and the process runner they spawn through in production.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use aidp_agents::{AgentProvider, ProvidersConfig};
use aidp_core::process_runner::ProcessRunner;
use aidp_core::usage_reader::UsageReader;
use aidp_provider_claude::claude_provider::{ClaudeCodeProvider, CLAUDE_PROVIDER_ID};
use aidp_provider_claude::claude_runner::ClaudeProcessRunner;
use aidp_provider_claude::models::ClaudeUsageReader;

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

/// The built-in provider `providers.default` of `~/.aidp/config.json` names, claude when unset.
pub fn default_provider() -> Option<Arc<dyn AgentProvider>> {
    let config = aidp_core::vault::home_dir()
        .and_then(|home| ProvidersConfig::load(&home).ok())
        .unwrap_or_default();
    builtin_providers(production_runner(), &config).remove(config.default_id())
}

/// The default provider's transcript usage reader, reading `projects_dir` or the provider's own location.
pub fn usage_reader(projects_dir: Option<PathBuf>) -> Arc<dyn UsageReader> {
    Arc::new(ClaudeUsageReader::new(projects_dir))
}

/// The runner that spawns real agent processes.
pub fn production_runner() -> Arc<dyn ProcessRunner> {
    Arc::new(ClaudeProcessRunner)
}

#[cfg(test)]
#[path = "../tests/unit/claude_argv_golden_tests.rs"]
mod claude_argv_golden_tests;

#[cfg(test)]
#[path = "../tests/unit/claude_stdin_tests.rs"]
mod claude_stdin_tests;
