//! The providers the gateway ships with and the process runner they spawn through in production.

use std::collections::BTreeMap;
use std::sync::Arc;

use aidp_agents::{AgentError, AgentProvider, ProvidersConfig};
use aidp_core::process_runner::ProcessRunner;
use aidp_provider_claude::claude_provider::{ClaudeCodeProvider, CLAUDE_PROVIDER_ID};
use aidp_provider_claude::claude_runner::ClaudeProcessRunner;

use crate::session_error::SessionError;

const NO_HOME_MESSAGE: &str = "cannot locate the home directory";

/// The stored Claude transcript of `session_id` under `project_path`, read from `~/.claude/projects`.
fn find_claude_session(project_path: &str, session_id: &str) -> Result<String, AgentError> {
    let home = aidp_core::vault::home_dir()
        .ok_or_else(|| AgentError::Config(NO_HOME_MESSAGE.to_string()))?;
    match crate::claude_sessions::find(&home, project_path, session_id) {
        Ok(found) => Ok(found.id),
        Err(SessionError::NotFound(message)) => Err(AgentError::NotFound(message)),
        Err(error) => Err(AgentError::Config(error.to_string())),
    }
}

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
    let claude = ClaudeCodeProvider::new(runner)
        .with_entry(config.program_for(CLAUDE_PROVIDER_ID), args)
        .with_session_finder(Arc::new(find_claude_session));
    BTreeMap::from([(
        CLAUDE_PROVIDER_ID.to_string(),
        Arc::new(claude) as Arc<dyn AgentProvider>,
    )])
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
