//! Hermes CLI provider: command-line construction and stream-json events over a [`ProcessRunner`].

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use std::time::Duration;

use aidp_agents::{
    AgentError, AgentHandle, AgentProvider, AgentSpec, Capabilities, InteractiveCommand,
    InteractiveRequest, ModelChoice, ProviderEntry,
};
use aidp_core::process_runner::ProcessRunner;
use aidp_provider_stdio::launch::{is_reserved_env, launch_env};
use aidp_provider_stdio::{start_session, SessionSetup};

use crate::hermes_launch::{unenforced_restrictions, validate_launch};
use crate::hermes_program::hermes_program;
use crate::hermes_turns::HermesDialect;
use crate::models::constants::hermes_acp::CATALOG_REFRESH_FAILED;
use crate::models::constants::hermes_cost::ARCHIVE_READ_FAILED_MESSAGE;
use crate::models::constants::hermes_launch::{
    DEFAULT_MODEL_TIER, DISPLAY_NAME, HERMES_EFFORTS, INACTIVITY_TIMEOUT, MODEL_FLAG,
    REASONING_FLAG, RESERVED_ENV_PREFIXES, RESUME_FLAG, SESSION_ENV, STARTUP_TIMEOUT,
};
use crate::models::constants::hermes_messages::{INVALID_SESSION_ID, UNENFORCED_LOG_MESSAGE};
use crate::models::constants::hermes_quota::QUOTA_MARKERS;
use crate::models::constants::hermes_usage::{ANTHROPIC_PROVIDER, SUBSCRIPTION_PROVIDERS};
use crate::models::enums::HermesTransport;
pub use crate::models::HermesProvider;

impl HermesProvider {
    /// The catalog `hermes acp` reports (cached), `None` when Hermes cannot be probed.
    fn acp_catalog(&self) -> Option<crate::models::AcpCatalog> {
        let program = self.executable().ok()?;
        let env: Vec<_> = self.provider_env().ok()?.into_iter().collect();
        crate::hermes_catalog::acp_catalog(&program, &env)
    }

    /// A provider of the configured `id` running `program` with the entry's arguments, environment and rules.
    pub fn new(
        runner: Arc<dyn ProcessRunner>,
        id: &str,
        program: &str,
        entry: &ProviderEntry,
    ) -> Self {
        Self {
            runner,
            id: id.to_string(),
            program: program.to_string(),
            entry: entry.clone(),
            startup_timeout: STARTUP_TIMEOUT,
            inactivity_timeout: INACTIVITY_TIMEOUT,
        }
    }

    /// The same provider with its own startup and inactivity timeouts.
    pub fn with_timeouts(mut self, startup: Duration, inactivity: Duration) -> Self {
        self.startup_timeout = startup;
        self.inactivity_timeout = inactivity;
        self
    }

    /// The environment of the entry for this launch: `env` plus the `env_from` variables read now.
    fn provider_env(&self) -> Result<BTreeMap<String, String>, AgentError> {
        self.entry
            .resolved_env(&self.id, |name| std::env::var(name).ok())
    }

    /// `requested` when set, else the first catalog model, else the `medium` tier model of the entry.
    fn model_or_default(&self, requested: Option<&str>) -> Option<String> {
        requested
            .filter(|model| !model.is_empty())
            .or_else(|| self.entry.catalog.first().map(|choice| choice.id.as_str()))
            .or_else(|| {
                self.entry
                    .models
                    .get(DEFAULT_MODEL_TIER)
                    .map(String::as_str)
                    .filter(|model| !model.trim().is_empty())
            })
            .map(str::to_string)
    }
}

impl AgentProvider for HermesProvider {
    fn id(&self) -> &str {
        &self.id
    }

    fn display_name(&self) -> String {
        DISPLAY_NAME.to_string()
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities {
            native_skills: false,
            hooks: false,
            permission_host: false,
            structured_output: false,
            resume: true,
            cost_reporting: false,
            fork: false,
            images: HermesTransport::from_env() == HermesTransport::Acp,
        }
    }

    /// The cost the agent announced, else priced from the entry's `prices`; `None` when unpriced.
    fn cost_usd(
        &self,
        model: Option<&str>,
        usage: &aidp_agents::TokenUsage,
        reported: Option<f64>,
    ) -> Option<f64> {
        reported.or_else(|| aidp_agents::priced_by_entry(&self.entry, model, usage))
    }

    fn on_subscription(&self) -> bool {
        crate::hermes_usage::provider_flag(&self.entry.args).is_some_and(|provider| {
            SUBSCRIPTION_PROVIDERS
                .iter()
                .any(|known| known.eq_ignore_ascii_case(provider))
        })
    }

    fn own_subscription(&self) -> bool {
        self.on_subscription()
            && crate::hermes_usage::provider_flag(&self.entry.args)
                .is_some_and(|provider| !provider.eq_ignore_ascii_case(ANTHROPIC_PROVIDER))
    }

    fn quota_markers(&self) -> &'static [&'static str] {
        QUOTA_MARKERS
    }

    fn reserved_env(&self, name: &str) -> bool {
        is_reserved_env(&RESERVED_ENV_PREFIXES, name)
    }

    fn validate_spec(&self, spec: &AgentSpec) -> Result<(), AgentError> {
        self.provider_env()?;
        validate_launch(spec, self.entry.unenforced_rules)
    }

    fn unenforced_restrictions(&self, spec: &AgentSpec) -> Vec<String> {
        unenforced_restrictions(spec)
    }

    fn validate_session_id(&self, session_id: &str) -> Result<(), AgentError> {
        if crate::hermes_launch::is_hermes_session_id(session_id) {
            return Ok(());
        }
        Err(AgentError::Config(INVALID_SESSION_ID.to_string()))
    }

    /// The models the entry maps, each with every reasoning level: Hermes reads its endpoint from its own config.
    fn models(&self) -> Vec<ModelChoice> {
        let mut choices = aidp_agents::entry_catalog(&self.entry, Vec::new(), |model| {
            ModelChoice::new(model, &HERMES_EFFORTS)
        });
        if let Some(catalog) = self.acp_catalog() {
            for (value, label) in &catalog.models {
                if choices.iter().all(|choice| &choice.id != value) {
                    let mut choice = ModelChoice::new(value, &[]);
                    choice.label.clone_from(label);
                    choice.efforts = if catalog.efforts.is_empty() {
                        HERMES_EFFORTS
                            .iter()
                            .map(|effort| (*effort).to_string())
                            .collect()
                    } else {
                        catalog.efforts.clone()
                    };
                    choice.default_effort.clone_from(&catalog.default_effort);
                    choices.push(choice);
                }
            }
        } else {
            let config = crate::hermes_config::read_config().unwrap_or_default();
            for entry in crate::hermes_config::parse_catalog(&config) {
                let id = entry.id();
                if choices.iter().all(|choice| choice.id != id) {
                    let mut choice = ModelChoice::new(&id, &HERMES_EFFORTS);
                    choice.label = format!("{} · {}", entry.provider, entry.model);
                    choices.push(choice);
                }
            }
        }
        choices
    }

    fn refresh_models(&self) -> Result<(), AgentError> {
        let program = self.executable()?;
        let env = self.provider_env()?;
        let home = crate::hermes_cost::hermes_home(|name| {
            env.get(name).cloned().or_else(|| std::env::var(name).ok())
        });
        let env: Vec<_> = env.into_iter().collect();
        if crate::hermes_catalog::refresh_acp_catalog(&program, &env, home.as_deref()) {
            return Ok(());
        }
        Err(AgentError::Spawn(CATALOG_REFRESH_FAILED.to_string()))
    }

    fn archived_sessions(&self, session_ids: &[String]) -> HashMap<String, bool> {
        let env = self.provider_env().unwrap_or_default();
        let Some(database) = crate::hermes_cost::state_db_path(|name| {
            env.get(name).cloned().or_else(|| std::env::var(name).ok())
        }) else {
            return HashMap::new();
        };
        crate::hermes_cost::archived_sessions(&database, session_ids).unwrap_or_else(|error| {
            tracing::warn!(%error, "{ARCHIVE_READ_FAILED_MESSAGE}");
            HashMap::new()
        })
    }

    fn executable(&self) -> Result<std::path::PathBuf, AgentError> {
        hermes_program(&self.program, self.entry.program.is_some())
    }

    fn quota(
        &self,
        known: Option<&aidp_agents::QuotaSubscription>,
    ) -> Option<aidp_agents::QuotaReport> {
        let program = match self.executable() {
            Ok(program) => program,
            Err(error) => return Some(aidp_agents::QuotaReport::failed(error.to_string())),
        };
        let env: Vec<_> = match self.provider_env() {
            Ok(env) => env.into_iter().collect(),
            Err(error) => return Some(aidp_agents::QuotaReport::failed(error.to_string())),
        };
        let provider = crate::hermes_usage::provider_flag(&self.entry.args);
        crate::hermes_usage::read_usage(&program, provider, &env, known)
    }

    fn interactive_command(
        &self,
        request: &InteractiveRequest,
    ) -> Result<InteractiveCommand, AgentError> {
        let mut args = self.entry.args.clone();
        let mut session_id = None;
        if let Some(id) = request.session_id.as_deref().filter(|id| !id.is_empty()) {
            self.validate_session_id(id)?;
            if request.resume {
                args.extend([RESUME_FLAG.to_string(), id.to_string()]);
                session_id = Some(id.to_string());
            }
        }
        let model = self.model_or_default(request.model.as_deref());
        if let Some(model) = &model {
            args.extend([MODEL_FLAG.to_string(), model.clone()]);
        }
        if let Some(effort) = aidp_agents::accepted_effort(
            &self.models(),
            model.as_deref(),
            request.effort.as_deref(),
        ) {
            args.extend([REASONING_FLAG.to_string(), effort.to_string()]);
        }
        args.extend(request.extra_args.iter().cloned());
        let program = self
            .executable()
            .map(|path| path.to_string_lossy().into_owned())
            .unwrap_or_else(|_| self.program.clone());
        Ok(InteractiveCommand {
            program,
            args,
            env: self.provider_env()?,
            env_remove: Vec::new(),
            session_id,
        })
    }

    /// Starts a session with no process: each message, the first through `send_prompt`, runs the CLI once.
    fn start(&self, mut spec: AgentSpec) -> Result<AgentHandle, AgentError> {
        spec.model = self.model_or_default(spec.model.as_deref());
        spec.effort = aidp_agents::accepted_effort(
            &self.models(),
            spec.model.as_deref(),
            spec.effort.as_deref(),
        )
        .map(str::to_string);
        validate_launch(&spec, self.entry.unenforced_rules)?;
        let program = hermes_program(&self.program, self.entry.program.is_some())?;
        spec.env
            .retain(|name, _| !SESSION_ENV.contains(&name.as_str()));
        let (env, mut secrets) = launch_env(&spec, self.provider_env()?, &RESERVED_ENV_PREFIXES);
        secrets.extend(aidp_agents::redact::mcp_secret_values(
            spec.mcp_hub.as_deref(),
        ));
        let unenforced = unenforced_restrictions(&spec);
        if !unenforced.is_empty() {
            tracing::warn!(rules = ?unenforced, "{UNENFORCED_LOG_MESSAGE}");
        }
        if HermesTransport::from_env() == HermesTransport::Acp {
            return self.start_acp(spec, program, env, secrets);
        }
        Ok(start_session::<HermesDialect>(SessionSetup {
            runner: self.runner.clone(),
            program,
            fixed_args: self.entry.args.clone(),
            spec,
            env,
            secrets,
            startup_timeout: self.startup_timeout,
            inactivity_timeout: self.inactivity_timeout,
        }))
    }
}

#[cfg(test)]
#[path = "../tests/unit/hermes_provider_tests.rs"]
mod tests;
