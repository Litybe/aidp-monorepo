//! The providers the gateway ships with and the process runner they spawn through in production.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use aidp_agents::{AgentProvider, ProviderRunner, ProvidersConfig};
use aidp_core::process_runner::ProcessRunner;
use aidp_core::usage_reader::UsageReader;
use aidp_provider_antigravity::antigravity_provider::AntigravityProvider;
use aidp_provider_claude::claude_provider::{ClaudeCodeProvider, CLAUDE_PROVIDER_ID};
use aidp_provider_claude::claude_runner::ClaudeProcessRunner;
use aidp_provider_claude::models::ClaudeUsageReader;
use aidp_provider_gemini::gemini_provider::GeminiProvider;
use aidp_provider_hermes::hermes_provider::HermesProvider;

/// One provider per runnable id: `claude`, then every config entry declaring a runner. An alias
/// reports its own id and launches with its entry's program, args and environment.
pub fn builtin_providers(
    runner: Arc<dyn ProcessRunner>,
    config: &ProvidersConfig,
) -> BTreeMap<String, Arc<dyn AgentProvider>> {
    std::iter::once(CLAUDE_PROVIDER_ID)
        .chain(config.entries.keys().map(String::as_str))
        .filter_map(|id| {
            let entry = config.entries.get(id).cloned().unwrap_or_default();
            let provider: Arc<dyn AgentProvider> = match config.runner_of(id)? {
                ProviderRunner::Claude => {
                    let claude = ClaudeCodeProvider::new(runner.clone())
                        .with_entry(config.program_for(id), entry.args.clone());
                    if id == CLAUDE_PROVIDER_ID {
                        Arc::new(claude)
                    } else {
                        Arc::new(claude.with_alias(id, &entry))
                    }
                }
                ProviderRunner::Gemini => Arc::new(GeminiProvider::new(
                    runner.clone(),
                    id,
                    &config.program_for(id)?,
                    &entry,
                )),
                ProviderRunner::Antigravity => Arc::new(AntigravityProvider::new(
                    runner.clone(),
                    id,
                    &config.program_for(id)?,
                    &entry,
                )),
                ProviderRunner::Hermes => Arc::new(HermesProvider::new(
                    runner.clone(),
                    id,
                    &config.program_for(id)?,
                    &entry,
                )),
            };
            Some((id.to_string(), provider))
        })
        .collect()
}

/// True when `name` is reserved by a provider of `all` other than `provider`, and not by `provider` itself.
pub fn is_foreign_env(
    all: &[Arc<dyn AgentProvider>],
    provider: &dyn AgentProvider,
    name: &str,
) -> bool {
    !provider.reserved_env(name)
        && all
            .iter()
            .any(|other| other.id() != provider.id() && other.reserved_env(name))
}

/// The variables of the daemon's environment that only another provider of `all` reserves: the
/// child of `provider` must not inherit them.
pub fn inherited_foreign_env(
    all: &[Arc<dyn AgentProvider>],
    provider: &dyn AgentProvider,
) -> Vec<String> {
    std::env::vars_os()
        .filter_map(|(name, _)| name.into_string().ok())
        .filter(|name| is_foreign_env(all, provider, name))
        .collect()
}

/// The provider `id` of `config` on the production runner; `None` when it has no runner.
pub fn provider_for(config: &ProvidersConfig, id: &str) -> Option<Arc<dyn AgentProvider>> {
    builtin_providers(production_runner(), config).remove(id)
}

/// The ids of `config`'s providers that draw on a subscription, as production launches them.
pub fn subscription_providers(config: &ProvidersConfig) -> Vec<String> {
    builtin_providers(production_runner(), config)
        .into_iter()
        .filter(|(_, provider)| provider.on_subscription())
        .map(|(id, _)| id)
        .collect()
}

/// The ids among [`subscription_providers`] that run on an account of their own.
pub fn isolated_subscription_providers(config: &ProvidersConfig) -> Vec<String> {
    builtin_providers(production_runner(), config)
        .into_iter()
        .filter(|(_, provider)| provider.on_subscription() && provider.own_subscription())
        .map(|(id, _)| id)
        .collect()
}

/// The file `id` launches, resolved as its launch does; a provider with no runner is looked up
/// by `program` on `PATH`.
pub fn provider_executable(config: &ProvidersConfig, id: &str, program: &str) -> Option<PathBuf> {
    match provider_for(config, id) {
        Some(provider) => provider.executable().ok(),
        None => aidp_core::program::resolve_program(program),
    }
}

/// The built-in provider `providers.default` of `~/.aidp/config.json` names, claude when unset.
pub fn default_provider() -> Option<Arc<dyn AgentProvider>> {
    let config = aidp_util::paths::home_dir()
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
    aidp_core::host_runner::installed().unwrap_or_else(|| Arc::new(ClaudeProcessRunner))
}

/// The model map and default option name of the Hermes configuration.
pub fn hermes_model_map() -> (
    Vec<aidp_provider_hermes::hermes_config::MapOption>,
    Option<String>,
) {
    let yaml = aidp_provider_hermes::hermes_config::read_config().unwrap_or_default();
    (
        aidp_provider_hermes::hermes_config::parse_model_map(&yaml),
        aidp_provider_hermes::hermes_config::parse_default_map_option(&yaml),
    )
}

/// The text of a Hermes sub-agent transcript, `None` when it is missing.
pub fn hermes_transcript(requested: &str) -> Option<String> {
    aidp_provider_hermes::hermes_config::read_transcript(requested)
}

/// Token usage and estimated cost of the direct child sub-agents of a Hermes session.
pub fn hermes_subagent_usages(
    parent_session_id: &str,
    provider_id: Option<&str>,
) -> Vec<aidp_api_types::SubagentUsage> {
    let mut prices = BTreeMap::new();
    let config = aidp_util::paths::home_dir().and_then(|home| ProvidersConfig::load(&home).ok());
    let is_hermes = provider_id.is_some_and(|id| {
        id == aidp_agents::ProviderRunner::Hermes.as_str()
            || config
                .as_ref()
                .and_then(|cfg| cfg.entries.get(id))
                .and_then(|entry| entry.runner)
                == Some(aidp_agents::ProviderRunner::Hermes)
    });
    if !is_hermes {
        return Vec::new();
    }
    let Some(database) =
        aidp_provider_hermes::hermes_cost::state_db_path(|name| std::env::var(name).ok())
    else {
        return Vec::new();
    };
    if let Some(config) = config {
        for entry in config.entries.values() {
            prices.extend(entry.prices.iter().map(|(k, v)| (k.clone(), *v)));
        }
        if let Some(entry) = provider_id.and_then(|id| config.entries.get(id)) {
            prices.extend(entry.prices.iter().map(|(k, v)| (k.clone(), *v)));
        }
    }
    aidp_provider_hermes::hermes_cost::subagent_usages(&database, parent_session_id, &prices)
        .unwrap_or_else(|error| {
            tracing::warn!(parent = parent_session_id, %error, "hermes subagent usage read failed");
            Vec::new()
        })
        .into_iter()
        .map(|row| aidp_api_types::SubagentUsage {
            id: row.id,
            model: row.model,
            started_at: row.started_at_ms,
            input_tokens: row.input_tokens,
            output_tokens: row.output_tokens,
            cache_read_tokens: row.cache_read_tokens,
            cache_write_tokens: row.cache_write_tokens,
            cost_usd: row.cost_usd,
        })
        .collect()
}

#[cfg(test)]
#[path = "../tests/unit/claude_argv_recorder.rs"]
mod claude_argv_recorder;

#[cfg(test)]
#[path = "../tests/unit/claude_argv_golden_tests.rs"]
mod claude_argv_golden_tests;

#[cfg(test)]
#[path = "../tests/unit/claude_stdin_tests.rs"]
mod claude_stdin_tests;
