use aidp_util::names::AIDP_DIR;
use std::path::{Path, PathBuf};

use crate::models::constants::provider_config::{BUILTIN_ENTRY_RULE, EMPTY_ENV_NAME, ENV_CONFLICT};
use crate::models::constants::routing::{AUTO_PROVIDER, ROUTING_KEY};
use crate::models::enums::agent_error::AgentError;
use crate::models::enums::provider_origin::ProviderOrigin;
use crate::models::enums::provider_runner::ProviderRunner;
pub use crate::models::providers_config::ProvidersConfig;
use crate::models::routing_config::RoutingConfig;

/// Programs of the built-in providers, by their name on `PATH`.
pub const CLAUDE_PROGRAM: &str = "claude";
pub const GEMINI_PROGRAM: &str = "gemini";
pub const ANTIGRAVITY_PROGRAM: &str = "agy";
pub const HERMES_PROGRAM: &str = "hermes";

pub const CLAUDE_PROVIDER: &str = "claude";
pub const CLAUDE_HOME_DIR: &str = ".claude";
pub const CLAUDE_HOME_JSON: &str = ".claude.json";
/// The provider of records that name none: they predate multiple providers.
pub const LEGACY_PROVIDER: &str = CLAUDE_PROVIDER;
pub const FAKE_PROVIDER: &str = "fake";
pub const BUILTIN_PROVIDERS: &[&str] = &[CLAUDE_PROVIDER, FAKE_PROVIDER];
pub const PROVIDERS_KEY: &str = "providers";
pub const PROVIDER_VERSION_ARG: &str = "--version";
const CONFIG_FILE: &str = "config.json";

impl ProvidersConfig {
    /// Reads and validates the `providers` key; absent means the default config.
    pub fn from_config_json(config: &serde_json::Value) -> Result<Self, AgentError> {
        let mut parsed: Self = match config.get(PROVIDERS_KEY) {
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

    /// The file `load` reads under `home`.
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

    /// Refuses a `default` naming an unknown provider, an entry named `auto`, a built-in id declared
    /// as an alias, an entry whose environment is ambiguous or names an empty variable, and a
    /// routing chain that is empty, names unknown providers or contains `auto`.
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
        for (id, entry) in &self.entries {
            let rule = if BUILTIN_PROVIDERS.contains(&id.as_str())
                && (entry.runner.is_some() || entry.env_names().next().is_some())
            {
                Some(BUILTIN_ENTRY_RULE)
            } else if entry
                .env
                .keys()
                .any(|name| entry.env_from.contains_key(name))
            {
                Some(ENV_CONFLICT)
            } else if entry
                .env_names()
                .chain(entry.env_from.values().map(String::as_str))
                .any(str::is_empty)
            {
                Some(EMPTY_ENV_NAME)
            } else {
                None
            };
            if let Some(rule) = rule {
                return Err(AgentError::Config(format!("provider `{id}` {rule}")));
            }
        }
        self.validate_routing()
    }

    fn validate_routing(&self) -> Result<(), AgentError> {
        let routing = &self.routing;
        let utilization = routing.max_utilization;
        if !(utilization > 0.0 && utilization <= 1.0) {
            return Err(AgentError::ConfigField {
                path: format!("{ROUTING_KEY}.max_utilization"),
                message: format!(
                    "{ROUTING_KEY}.max_utilization must be in (0, 1], got {utilization}"
                ),
            });
        }
        let rules = routing.rules.iter().enumerate().map(|(index, rule)| {
            (
                format!("{ROUTING_KEY}.rules[{}].use", rule.name),
                format!("{ROUTING_KEY}.rules.{index}.use"),
                &rule.use_chain,
            )
        });
        let chains = std::iter::once((
            format!("{ROUTING_KEY}.default"),
            format!("{ROUTING_KEY}.default"),
            &routing.default,
        ))
        .chain(rules);
        for (label, path, chain) in chains {
            self.validate_chain(&label, &path, chain)?;
        }
        if let Some((index, rule)) = routing
            .rules
            .iter()
            .enumerate()
            .find(|(_, rule)| rule.use_chain.is_empty())
        {
            return Err(AgentError::ConfigField {
                path: format!("{ROUTING_KEY}.rules.{index}.use"),
                message: format!(
                    "{ROUTING_KEY} rule `{}` has an empty `use` chain",
                    rule.name
                ),
            });
        }
        Ok(())
    }

    fn validate_chain(&self, label: &str, path: &str, chain: &[String]) -> Result<(), AgentError> {
        let at = |message: String| AgentError::ConfigField {
            path: path.to_string(),
            message,
        };
        if chain.iter().any(|id| id == AUTO_PROVIDER) {
            return Err(at(format!("{label} cannot contain `{AUTO_PROVIDER}`")));
        }
        let unknown: Vec<&str> = chain
            .iter()
            .filter(|id| !self.knows(id))
            .map(String::as_str)
            .collect();
        if unknown.is_empty() {
            return Ok(());
        }
        Err(at(format!(
            "{label} names unknown provider(s): {}",
            unknown.join(", ")
        )))
    }

    /// The runner an id launches on: its entry's, else the one of the built-in `claude`.
    pub fn runner_of(&self, id: &str) -> Option<ProviderRunner> {
        self.entries
            .get(id)
            .and_then(|entry| entry.runner)
            .or((id == CLAUDE_PROVIDER).then_some(ProviderRunner::Claude))
    }

    /// Program a provider runs: its `program`, else its runner's, else its id; `None` for `fake`.
    pub fn program_for(&self, id: &str) -> Option<String> {
        if id == FAKE_PROVIDER {
            return None;
        }
        let configured = self.entries.get(id).and_then(|entry| entry.program.clone());
        Some(configured.unwrap_or_else(|| match self.runner_of(id) {
            Some(ProviderRunner::Claude) => CLAUDE_PROGRAM.to_string(),
            Some(ProviderRunner::Gemini) => GEMINI_PROGRAM.to_string(),
            Some(ProviderRunner::Antigravity) => ANTIGRAVITY_PROGRAM.to_string(),
            Some(ProviderRunner::Hermes) => HERMES_PROGRAM.to_string(),
            None => id.to_string(),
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
