//! The provider and runtime-environment side of the session manager: registry, config reload, rate limits.

use super::*;
use aidp_agents::models::model_map::ModelMap;
use aidp_agents::models::rate_limit_window::RateLimitWindow;

impl SessionManager {
    /// Gives child agents this instance's environment, overriding conflicting launch values.
    pub fn with_runtime_environment(
        self: Arc<Self>,
        environment: BTreeMap<String, String>,
    ) -> Arc<Self> {
        *lock(&self.runtime_environment) = Some(environment);
        self
    }

    /// Gives launches the servers they can plug in without the hub; the first reader stays.
    pub fn with_mcp_catalog(
        self: Arc<Self>,
        reader: crate::models::mcp_catalog_reader::McpCatalogReader,
    ) -> Arc<Self> {
        let _ = self.mcp_catalog.set(reader);
        self
    }

    /// Ephemeral MCP definitions shared by every launch path of this runtime.
    pub fn mcp_hub(&self) -> &crate::mcp_hub_store::McpHubStore {
        &self.mcp_hub
    }

    pub fn mcp_configurations(
        &self,
    ) -> &Arc<crate::models::mcp_configuration_registry::McpConfigurationRegistry> {
        &self.mcp_configurations
    }

    pub fn runtime_environment(&self) -> BTreeMap<String, String> {
        lock(&self.runtime_environment).clone().unwrap_or_default()
    }

    pub fn configured_skill_root(&self) -> Option<PathBuf> {
        lock(&self.runtime_environment)
            .as_ref()
            .and_then(|environment| environment.get(SKILL_ROOT_ENV).map(PathBuf::from))
            .or_else(skill_root)
    }

    pub(super) fn configured_vault(
        &self,
    ) -> anyhow::Result<Option<aidp_core::models::vault::Vault>> {
        let environment = lock(&self.runtime_environment);
        let Some(environment) = environment.as_ref() else {
            return Ok(aidp_core::vault::resolve_global());
        };
        let Some(value) = environment.get(aidp_util::env::VAULT_ENV) else {
            return Ok(None);
        };
        if aidp_core::vault::is_disabled(value) || value.trim().is_empty() {
            return Ok(None);
        }
        let root = Path::new(value);
        if !root.is_absolute() {
            bail!("instance AIDP_VAULT must be an absolute path or off");
        }
        Ok(aidp_core::vault::resolve(Some(root), root))
    }

    /// Registers `provider` under `id`, replacing any provider already there.
    pub fn with_provider(self: Arc<Self>, id: &str, provider: Arc<dyn AgentProvider>) -> Arc<Self> {
        lock(&self.providers).insert(id.to_string(), provider);
        self
    }

    /// Sets the provider defaults and the tier-to-model mapping used at launch.
    pub fn with_providers_config(self: Arc<Self>, config: ProvidersConfig) -> Arc<Self> {
        self.set_providers_config(config);
        self
    }

    /// Swaps in `config` and the providers it declares, atomically for every launch. Live
    /// sessions keep the provider they started with; a provider the config no longer declares
    /// leaves the registry and loses its cooldown and rate-limit snapshot.
    pub fn set_providers_config(&self, config: ProvidersConfig) {
        *lock(&self.providers_error) = None;
        let rebuilt = crate::builtin_providers::builtin_providers(self.runner.clone(), &config);
        let mut current = lock(&self.providers_config);
        let mut providers = lock(&self.providers);
        let before: Vec<String> = providers.keys().cloned().collect();
        for id in current.entries.keys().chain(config.entries.keys()) {
            if current.runner_of(id).is_some() || config.runner_of(id).is_some() {
                providers.remove(id);
            }
        }
        providers.extend(
            rebuilt.into_iter().filter(|(id, _)| {
                config.entries.contains_key(id) || current.entries.contains_key(id)
            }),
        );
        *current = config;
        let removed: Vec<String> = before
            .into_iter()
            .filter(|id| !providers.contains_key(id))
            .collect();
        self.forget_routing_of(&removed);
    }

    /// The providers config launches resolve against now.
    pub fn providers_config(&self) -> ProvidersConfig {
        lock(&self.providers_config).clone()
    }

    /// Refuses a launch `env` that sets a variable any provider reserves for its own entry.
    pub(super) fn refuse_reserved_env(&self, env: &BTreeMap<String, String>) -> anyhow::Result<()> {
        let providers = self.providers();
        match env
            .keys()
            .find(|name| providers.iter().any(|provider| provider.reserved_env(name)))
        {
            Some(name) => bail!(
                "{}: {name}",
                "env sets a variable only a provider entry may set; name it in config.json providers"
            ),
            None => Ok(()),
        }
    }

    /// Drops from `env` the variables only another registered provider reserves and returns the
    /// daemon's inherited ones among them, which `provider`'s child must not see either.
    pub(super) fn strip_foreign_env(
        &self,
        provider: &Arc<dyn AgentProvider>,
        env: &mut Vec<(String, String)>,
    ) -> Vec<String> {
        let all = self.providers();
        env.retain(|(name, _)| {
            !crate::builtin_providers::is_foreign_env(&all, provider.as_ref(), name)
        });
        crate::builtin_providers::inherited_foreign_env(&all, provider.as_ref())
    }

    /// Why config.json's providers or routing could not be read, `None` when they were.
    pub fn providers_error(&self) -> Option<String> {
        lock(&self.providers_error).clone()
    }

    /// Every registered provider, by id.
    pub fn providers(&self) -> Vec<Arc<dyn AgentProvider>> {
        lock(&self.providers).values().cloned().collect()
    }

    /// The provider registered under `id`.
    pub fn provider_by_id(&self, id: &str) -> Option<Arc<dyn AgentProvider>> {
        lock(&self.providers).get(id).cloned()
    }

    /// The delegation options of the first provider that has some, else those of Hermes' own config.
    pub fn model_map(&self) -> ModelMap {
        self.providers()
            .iter()
            .find_map(|provider| provider.model_map())
            .or_else(|| self.unconfigured_hermes().model_map())
            .unwrap_or_default()
    }

    /// The sub-agent transcript at `requested`, from whichever provider owns it.
    pub fn subagent_transcript(&self, requested: &str) -> Option<String> {
        self.providers()
            .iter()
            .find_map(|provider| provider.subagent_transcript(requested))
            .or_else(|| self.unconfigured_hermes().subagent_transcript(requested))
    }

    /// The sub-agents of a session that ran on `provider_id`, registered or recorded as `hermes`.
    pub fn subagent_usages(
        &self,
        provider_id: &str,
        parent_session_id: &str,
    ) -> Vec<aidp_api_types::SubagentUsage> {
        let hermes = aidp_agents::ProviderRunner::Hermes.as_str();
        self.provider_by_id(provider_id)
            .or_else(|| (provider_id == hermes).then(|| self.unconfigured_hermes()))
            .map(|provider| provider.subagent_usages(parent_session_id))
            .unwrap_or_default()
    }

    fn unconfigured_hermes(&self) -> Arc<dyn AgentProvider> {
        crate::builtin_providers::unconfigured_hermes(self.runner.clone())
    }

    /// Capabilities reported by `provider_id`, or `None` when unknown.
    pub fn provider_capabilities(
        &self,
        provider_id: Option<&str>,
    ) -> Option<aidp_agents::Capabilities> {
        let id = provider_id?;
        lock(&self.providers)
            .get(id)
            .map(|provider| provider.capabilities())
    }

    /// Whether rewinding `record` can rewind its conversation too, which takes a fork of it.
    pub fn can_fork(&self, record: &SessionRecord) -> bool {
        record.session_id_for_resume().is_some()
            && self
                .provider_capabilities(record.provider.as_deref())
                .is_some_and(|capabilities| capabilities.fork)
    }

    /// The directories the registered providers keep inside a repository or worktree.
    pub fn workspace_dirs(&self) -> Vec<String> {
        let mut dirs: Vec<String> = Vec::new();
        for dir in self.providers().iter().filter_map(|p| p.workspace_dir()) {
            if !dirs.contains(&dir) {
                dirs.push(dir);
            }
        }
        dirs
    }

    /// Whether the default provider lets an autonomous session push `branch`.
    pub fn validate_push_branch(&self, branch: &str) -> Result<(), String> {
        let provider = self.default_provider().map_err(|error| error.to_string())?;
        provider
            .validate_spec(&AgentSpec {
                autonomous: true,
                allowed_push_branch: Some(branch.to_string()),
                ..AgentSpec::default()
            })
            .map_err(|error| match error {
                aidp_agents::models::enums::agent_error::AgentError::InvalidReply(message) => {
                    message
                }
                other => other.config_message().unwrap_or_else(|| other.to_string()),
            })
    }

    /// The provider a launch that names none runs on.
    pub fn default_provider(&self) -> anyhow::Result<Arc<dyn AgentProvider>> {
        let route = RouteRequest {
            role: AgentRole::Executor.as_str().to_string(),
            ..RouteRequest::default()
        };
        self.resolve_launch_provider(None, None, &route, None, false)
            .map(|launch| launch.provider)
    }

    pub fn rate_limit(&self) -> Option<RateLimitInfo> {
        lock(&self.rate_limit).clone()
    }

    /// The last subscription usage held, read from the history when a restart left none in memory.
    pub fn known_subscription(&self) -> Option<aidp_agents::QuotaSubscription> {
        let info = self
            .rate_limit()
            .or_else(|| self.rate_limit_history(1).pop())?;
        Some(aidp_agents::QuotaSubscription {
            five_hour: info.five_hour,
            seven_day: info.seven_day,
        })
    }

    /// Stores `next`, keeping the current window a window-less `next` does not carry until it resets.
    pub fn on_rate_limit(&self, mut next: RateLimitInfo) {
        let mut held = lock(&self.rate_limit);
        if let Some(current) = held.as_ref() {
            let now_secs = next.observed_at / 1000;
            let keep = |window: &mut Option<RateLimitWindow>, old: &Option<RateLimitWindow>| {
                if window.is_none() {
                    *window = old.clone().filter(|old| old.resets_at > now_secs);
                }
            };
            keep(&mut next.five_hour, &current.five_hour);
            keep(&mut next.seven_day, &current.seven_day);
        }
        let changed = held.as_ref().is_none_or(|c| {
            c.status != next.status
                || c.five_hour.as_ref().map(|w| w.utilization)
                    != next.five_hour.as_ref().map(|w| w.utilization)
                || c.seven_day.as_ref().map(|w| w.utilization)
                    != next.seven_day.as_ref().map(|w| w.utilization)
        });
        *held = Some(next.clone());
        drop(held);
        if changed {
            self.bus.emit(
                EVENT_RATE_LIMIT,
                json!(crate::models::rate_limit_event::RateLimitEvent {
                    five_hour: next.five_hour.as_ref().map(|w| w.utilization),
                    is_using_overage: next.is_using_overage,
                    seven_day: next.seven_day.as_ref().map(|w| w.utilization),
                    status: &next.status,
                }),
            );
            crate::usage::append_rate_limit(&self.state_dir, &next);
        }
    }

    /// Persisted rate-limit snapshot history, newest first (see `usage.rs`).
    pub fn rate_limit_history(&self, limit: usize) -> Vec<RateLimitInfo> {
        crate::usage::read_rate_limit_history(&self.state_dir, limit)
    }
}

/// The user's providers config, or the default one and the reason when the file is unreadable.
pub(super) fn load_providers_config() -> (ProvidersConfig, Option<String>) {
    let Some(home) = aidp_util::paths::home_dir() else {
        return (ProvidersConfig::default(), None);
    };
    match ProvidersConfig::load(&home) {
        Ok(config) => (config, None),
        Err(error) => {
            tracing::error!(target: SESSIONS_LOG_TARGET, "providers and routing of config.json refused, auto and alias launches are refused until it is fixed: {error}");
            (ProvidersConfig::default(), Some(error.to_string()))
        }
    }
}
