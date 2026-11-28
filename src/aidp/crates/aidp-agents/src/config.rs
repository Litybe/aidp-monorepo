use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::models::constants::routing::{AUTO_PROVIDER, ROUTING_KEY};
use crate::models::enums::agent_error::AgentError;
use crate::models::enums::provider_origin::ProviderOrigin;
use crate::models::enums::provider_runner::ProviderRunner;
use crate::models::provider_entry::ProviderEntry;
pub use crate::models::providers_config::ProvidersConfig;
use crate::models::routing_config::RoutingConfig;

pub const CLAUDE_PROVIDER: &str = "claude";
pub const CLAUDE_PROGRAM: &str = "claude";
pub const GEMINI_PROGRAM: &str = "gemini";
pub const FAKE_PROVIDER: &str = "fake";
pub const BUILTIN_PROVIDERS: &[&str] = &[CLAUDE_PROVIDER, FAKE_PROVIDER];
pub const PROVIDERS_KEY: &str = "providers";
pub const PROVIDER_VERSION_ARG: &str = "--version";
const AIDP_DIR: &str = ".aidp";
const CONFIG_FILE: &str = "config.json";

impl ProvidersConfig {
    /// Reads and validates the `providers` key; absent means the default config.
    pub fn from_config_json(config: &serde_json::Value) -> Result<Self, AgentError> {
        let mut parsed = match config.get(PROVIDERS_KEY) {
            Some(value) => serde_json::from_value(value.clone())
                .map_err(|error| AgentError::Config(error.to_string()))?,
            None => Self::default(),
        };
        parsed.routing = match config.get(ROUTING_KEY) {
            Some(value) => serde_json::from_value::<RoutingConfig>(value.clone())
                .map_err(|error| AgentError::Config(format!("{ROUTING_KEY}: {error}")))?,
            None => RoutingConfig::default(),
        };
        parsed.validate()?;
        Ok(parsed)
    }

    /// The user config file of a home directory.
    pub fn config_path(home: &Path) -> PathBuf {
        home.join(AIDP_DIR).join(CONFIG_FILE)
    }

    /// Loads `<home>/.aidp/config.json`; a missing file means the default config.
    pub fn load(home: &Path) -> Result<Self, AgentError> {
        let path = Self::config_path(home);
        if !path.exists() {
            return Ok(Self::default());
        }
        let text = std::fs::read_to_string(&path)?;
        let config: serde_json::Value =
            serde_json::from_str(&text).map_err(|error| AgentError::Config(error.to_string()))?;
        Self::from_config_json(&config)
    }

    /// True when the id is built in, declared in this config, or the reserved `auto`.
    pub fn knows(&self, id: &str) -> bool {
        id == AUTO_PROVIDER || BUILTIN_PROVIDERS.contains(&id) || self.entries.contains_key(id)
    }

    /// The configured default id, or `claude`.
    pub fn default_id(&self) -> &str {
        self.default.as_deref().unwrap_or(CLAUDE_PROVIDER)
    }

    /// Refuses a `default` naming an unknown provider, an entry named `auto`, and a routing chain
    /// that is empty, names unknown providers or contains `auto`.
    pub fn validate(&self) -> Result<(), AgentError> {
        if let Some(name) = self.default.as_ref().filter(|name| !self.knows(name)) {
            return Err(AgentError::UnknownProvider {
                name: name.clone(),
                origin: ProviderOrigin::ConfigDefault,
            });
        }
        if self.entries.contains_key(AUTO_PROVIDER) {
            return Err(AgentError::Config(format!(
                "`{AUTO_PROVIDER}` is reserved for the routing matrix and cannot name a provider"
            )));
        }
        self.validate_routing()
    }

    fn validate_routing(&self) -> Result<(), AgentError> {
        let routing = &self.routing;
        let utilization = routing.claude_max_utilization;
        if !(utilization > 0.0 && utilization <= 1.0) {
            return Err(AgentError::Config(format!(
                "{ROUTING_KEY}.claude_max_utilization must be in (0, 1], got {utilization}"
            )));
        }
        let rules = routing.rules.iter().map(|rule| {
            (
                format!("{ROUTING_KEY}.rules[{}].use", rule.name),
                &rule.use_chain,
            )
        });
        let chains =
            std::iter::once((format!("{ROUTING_KEY}.default"), &routing.default)).chain(rules);
        for (label, chain) in chains {
            self.validate_chain(&label, chain)?;
        }
        if let Some(rule) = routing.rules.iter().find(|rule| rule.use_chain.is_empty()) {
            return Err(AgentError::Config(format!(
                "{ROUTING_KEY} rule `{}` has an empty `use` chain",
                rule.name
            )));
        }
        Ok(())
    }

    fn validate_chain(&self, label: &str, chain: &[String]) -> Result<(), AgentError> {
        if chain.iter().any(|id| id == AUTO_PROVIDER) {
            return Err(AgentError::Config(format!(
                "{label} cannot contain `{AUTO_PROVIDER}`"
            )));
        }
        let unknown: Vec<&str> = chain
            .iter()
            .filter(|id| !self.knows(id))
            .map(String::as_str)
            .collect();
        if unknown.is_empty() {
            return Ok(());
        }
        Err(AgentError::Config(format!(
            "{label} names unknown provider(s): {}",
            unknown.join(", ")
        )))
    }

    /// True for a provider on a subscription: its runner rides one and its entry sets no endpoint.
    pub fn on_subscription(&self, id: &str) -> bool {
        self.runner_of(id)
            .is_some_and(ProviderRunner::rides_subscription)
            && !self
                .entries
                .get(id)
                .is_some_and(ProviderEntry::overrides_endpoint)
    }

    /// The runner an id launches on: the one its entry declares, else the built-in `claude`'s.
    pub fn runner_of(&self, id: &str) -> Option<ProviderRunner> {
        self.entries
            .get(id)
            .and_then(|entry| entry.runner)
            .or((id == CLAUDE_PROVIDER).then_some(ProviderRunner::Claude))
    }

    /// True for `claude` and for every entry declaring `runner: claude`.
    pub fn runs_on_claude(&self, id: &str) -> bool {
        id == CLAUDE_PROVIDER || self.runner_of(id) == Some(ProviderRunner::Claude)
    }

    /// True for every entry declaring `runner: gemini`.
    pub fn runs_on_gemini(&self, id: &str) -> bool {
        self.runner_of(id) == Some(ProviderRunner::Gemini)
    }

    /// Environment the sessions of a provider get on top of the daemon's; empty when none is set.
    pub fn env_for(&self, id: &str) -> BTreeMap<String, String> {
        self.entries
            .get(id)
            .map(|entry| entry.env.clone())
            .unwrap_or_default()
    }

    /// Program a provider runs: its `program`, else `claude` for a claude alias, `gemini` for a
    /// gemini one, else its id; `None` for `fake`.
    pub fn program_for(&self, id: &str) -> Option<String> {
        if id == FAKE_PROVIDER {
            return None;
        }
        let configured = self.entries.get(id).and_then(|entry| entry.program.clone());
        Some(configured.unwrap_or_else(|| {
            self.runner_of(id).map_or_else(
                || id.to_string(),
                |runner| runner.default_program().to_string(),
            )
        }))
    }

    /// Providers to probe: `claude` first, then every other configured one but `fake`.
    pub fn providers_to_probe(&self) -> Vec<(String, String)> {
        let configured = self
            .entries
            .keys()
            .map(String::as_str)
            .filter(|id| *id != CLAUDE_PROVIDER);
        std::iter::once(CLAUDE_PROVIDER)
            .chain(configured)
            .filter_map(|id| {
                self.program_for(id)
                    .map(|program| (id.to_string(), program))
            })
            .collect()
    }
}

#[cfg(test)]
#[path = "../tests/unit/config_tests.rs"]
mod config_tests;
