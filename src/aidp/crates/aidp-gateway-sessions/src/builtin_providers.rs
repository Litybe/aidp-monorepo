//! The providers the gateway ships with and the process runner they spawn through in production.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use aidp_agents::config::HERMES_PROGRAM;
use aidp_agents::{AgentProvider, ProviderEntry, ProviderLayout, ProviderRunner, ProvidersConfig};
use aidp_core::process_runner::ProcessRunner;
use aidp_core::usage_reader::UsageReader;
use aidp_provider_antigravity::{
    antigravity_provider::antigravity_layout, models::AntigravityProvider,
};
use aidp_provider_claude::claude_runner::ClaudeProcessRunner;
use aidp_provider_claude::models::ClaudeUsageReader;
use aidp_provider_claude::{claude_provider::CLAUDE_PROVIDER_ID, models::ClaudeCodeProvider};
use aidp_provider_gemini::models::GeminiProvider;
use aidp_provider_hermes::{hermes_provider::hermes_layout, models::HermesProvider};

/// One provider per runnable id: `claude`, then every config entry declaring a runner. An alias
/// reports its own id and launches with its entry's program, args and environment.
pub fn builtin_providers(
    runner: Arc<dyn ProcessRunner>,
    config: &ProvidersConfig,
) -> BTreeMap<String, Arc<dyn AgentProvider>> {
    std::iter::once(CLAUDE_PROVIDER_ID)
        .chain(config.entries.keys().map(String::as_str))
        .filter_map(|id| Some((id.to_string(), builtin_provider(&runner, config, id)?)))
        .collect()
}

fn builtin_provider(
    runner: &Arc<dyn ProcessRunner>,
    config: &ProvidersConfig,
    id: &str,
) -> Option<Arc<dyn AgentProvider>> {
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
    Some(provider)
}

/// Hermes with no entry, which still reads what the sessions of a removed or unreadable one left.
pub fn unconfigured_hermes(runner: Arc<dyn ProcessRunner>) -> Arc<dyn AgentProvider> {
    Arc::new(HermesProvider::new(
        runner,
        ProviderRunner::Hermes.as_str(),
        HERMES_PROGRAM,
        &ProviderEntry::default(),
    ))
}

/// Where the CLI of `runner` keeps its files, configured or not; empty when nothing reads them.
pub fn layout_of(runner: ProviderRunner) -> ProviderLayout {
    match runner {
        ProviderRunner::Antigravity => antigravity_layout(),
        ProviderRunner::Hermes => hermes_layout(),
        ProviderRunner::Claude | ProviderRunner::Gemini => ProviderLayout::default(),
    }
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
    builtin_provider(&production_runner(), config, id)
}

/// The ids of `config`'s providers that draw on a subscription, then those among them that run
/// on an account of their own.
pub fn subscription_providers(config: &ProvidersConfig) -> (Vec<String>, Vec<String>) {
    let mut providers = builtin_providers(production_runner(), config);
    providers.retain(|_, provider| provider.on_subscription());
    let isolated = providers
        .iter()
        .filter(|(_, provider)| provider.own_subscription())
        .map(|(id, _)| id.clone())
        .collect();
    (providers.into_keys().collect(), isolated)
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
        .and_then(|home| {
            ProvidersConfig::load(&home)
                .map_err(|error| {
                    let path = ProvidersConfig::config_path(&home);
                    tracing::warn!(path = %path.display(), %error, "providers config not loaded, defaults used");
                })
                .ok()
        })
        .unwrap_or_default();
    provider_for(&config, config.default_id())
}

/// The reader of Claude's transcripts, in `projects_dir` or Claude's own location.
pub fn usage_reader(projects_dir: Option<PathBuf>) -> Arc<dyn UsageReader> {
    Arc::new(ClaudeUsageReader::new(projects_dir))
}

/// The runner that spawns real agent processes.
pub fn production_runner() -> Arc<dyn ProcessRunner> {
    aidp_core::host_runner::installed().unwrap_or_else(|| Arc::new(ClaudeProcessRunner))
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

#[cfg(test)]
#[path = "../tests/unit/provider_layout_tests.rs"]
mod provider_layout_tests;
