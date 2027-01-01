//! Antigravity CLI provider: command-line construction and stream-json events over a [`ProcessRunner`].

use std::collections::BTreeMap;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

use aidp_agents::{
    AgentError, AgentHandle, AgentProvider, AgentSpec, Capabilities, ExternalSession,
    ExternalSessionSummary, InteractiveCommand, InteractiveRequest, ModelChoice, OwnedSession,
    ProviderEntry,
};
use aidp_core::process_runner::ProcessRunner;
use aidp_provider_stdio::launch::{is_reserved_env, launch_env};
use aidp_provider_stdio::{start_session, SessionSetup};

use crate::antigravity_catalog::{antigravity_catalog, launch_slug, list_models};
use crate::antigravity_launch::{unenforced_restrictions, validate_launch};
use crate::antigravity_program::antigravity_program;
use crate::antigravity_turns::AntigravityDialect;
use crate::models::constants::antigravity_catalog::LIST_MODELS_FAILED;
use crate::models::constants::antigravity_launch::{
    CONVERSATION_FLAG, DISPLAY_NAME, INACTIVITY_TIMEOUT, MODEL_FLAG, RESERVED_ENV_PREFIXES,
    STARTUP_TIMEOUT,
};
use crate::models::constants::antigravity_messages::{INVALID_SESSION_ID, UNENFORCED_LOG_MESSAGE};
use crate::models::constants::antigravity_quota::QUOTA_MARKERS;
pub use crate::models::AntigravityProvider;

impl AntigravityProvider {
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
            listed_models: Arc::default(),
            listing_started: Arc::default(),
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
}

impl AgentProvider for AntigravityProvider {
    fn id(&self) -> &str {
        &self.id
    }

    fn display_name(&self) -> String {
        DISPLAY_NAME.to_string()
    }

    /// Tokens at the entry's `prices`; a model the entry does not list is unknown, not free.
    fn cost_usd(
        &self,
        model: Option<&str>,
        usage: &aidp_agents::TokenUsage,
        _reported: Option<f64>,
    ) -> Option<f64> {
        aidp_agents::priced_by_entry(&self.entry, model, usage)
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
            images: false,
        }
    }

    fn on_subscription(&self) -> bool {
        true
    }

    fn own_subscription(&self) -> bool {
        true
    }

    fn quota_markers(&self) -> &'static [&'static str] {
        QUOTA_MARKERS
    }

    fn reserved_env(&self, name: &str) -> bool {
        is_reserved_env(&RESERVED_ENV_PREFIXES, name)
    }

    fn refresh_models(&self) -> Result<(), AgentError> {
        let env: Vec<(String, String)> = self.provider_env()?.into_iter().collect();
        let models = list_models(&self.executable()?, &env)
            .ok_or_else(|| AgentError::Spawn(LIST_MODELS_FAILED.to_string()))?;
        self.listing_started.store(true, Ordering::SeqCst);
        *aidp_core::sync::lock(&self.listed_models) = models;
        Ok(())
    }

    /// The catalog with what `agy models` printed; the first call starts that run in the background.
    fn models(&self) -> Vec<ModelChoice> {
        if !self.listing_started.swap(true, Ordering::SeqCst) {
            match self
                .executable()
                .and_then(|program| Ok((program, self.provider_env()?)))
            {
                Ok((program, env)) => {
                    let listed = Arc::clone(&self.listed_models);
                    let started = Arc::clone(&self.listing_started);
                    let env: Vec<(String, String)> = env.into_iter().collect();
                    std::thread::spawn(move || match list_models(&program, &env) {
                        Some(models) => *aidp_core::sync::lock(&listed) = models,
                        None => {
                            started.store(false, Ordering::SeqCst);
                            tracing::warn!("{LIST_MODELS_FAILED}");
                        }
                    });
                }
                Err(error) => {
                    self.listing_started.store(false, Ordering::SeqCst);
                    tracing::warn!(%error, "{LIST_MODELS_FAILED}");
                }
            }
        }
        let listed = aidp_core::sync::lock(&self.listed_models).clone();
        antigravity_catalog(&self.entry, &listed)
    }

    fn launched_model(&self, model: Option<&str>, effort: Option<&str>) -> Option<String> {
        launch_slug(&self.models(), model, effort).filter(|slug| Some(slug.as_str()) != model)
    }

    fn validate_spec(&self, spec: &AgentSpec) -> Result<(), AgentError> {
        self.provider_env()?;
        validate_launch(spec, self.entry.unenforced_rules)
    }

    fn unenforced_restrictions(&self, spec: &AgentSpec) -> Vec<String> {
        unenforced_restrictions(spec)
    }

    fn validate_session_id(&self, session_id: &str) -> Result<(), AgentError> {
        if aidp_agents::identifier::is_safe_identifier(session_id) {
            return Ok(());
        }
        Err(AgentError::Config(INVALID_SESSION_ID.to_string()))
    }

    fn executable(&self) -> Result<std::path::PathBuf, AgentError> {
        antigravity_program(&self.program, self.entry.program.is_some())
    }

    fn list_external_sessions(
        &self,
        project_path: &str,
        _owned: &[OwnedSession],
    ) -> Vec<ExternalSession> {
        aidp_util::paths::home_dir()
            .map(|home| crate::antigravity_sessions::list(&home, project_path))
            .unwrap_or_default()
    }

    fn list_all_external_sessions(&self, _owned: &[OwnedSession]) -> Vec<ExternalSessionSummary> {
        aidp_util::paths::home_dir()
            .map(|home| crate::antigravity_sessions::list_all(&home))
            .unwrap_or_default()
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
                args.extend([CONVERSATION_FLAG.to_string(), id.to_string()]);
                session_id = Some(id.to_string());
            }
        }
        if let Some(slug) = launch_slug(
            &self.models(),
            request.model.as_deref(),
            request.effort.as_deref(),
        ) {
            args.extend([MODEL_FLAG.to_string(), slug]);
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

    /// Dictation is built into the CLI, bound to F5 with no configuration.
    fn voice(&self) -> Option<aidp_agents::VoiceSupport> {
        Some(aidp_agents::VoiceSupport {
            key: "F5".to_string(),
            setup_needed: false,
        })
    }

    fn quota(
        &self,
        _known: Option<&aidp_agents::QuotaSubscription>,
    ) -> Option<aidp_agents::QuotaReport> {
        let read = || -> Result<_, AgentError> {
            let program = self.executable()?;
            let env: Vec<_> = self.provider_env()?.into_iter().collect();
            Ok(crate::antigravity_usage::read_usage(&program, &env))
        };
        Some(read().unwrap_or_else(|error| aidp_agents::QuotaReport::failed(error.to_string())))
    }

    /// Starts a session with no process: each message, the first through `send_prompt`, runs the CLI once.
    fn start(&self, mut spec: AgentSpec) -> Result<AgentHandle, AgentError> {
        spec.model = launch_slug(
            &self.models(),
            spec.model.as_deref(),
            spec.effort.as_deref(),
        );
        validate_launch(&spec, self.entry.unenforced_rules)?;
        let program = antigravity_program(&self.program, self.entry.program.is_some())?;
        let (env, secrets) = launch_env(&spec, self.provider_env()?, &RESERVED_ENV_PREFIXES);
        let unenforced = unenforced_restrictions(&spec);
        if !unenforced.is_empty() {
            tracing::warn!(rules = ?unenforced, "{UNENFORCED_LOG_MESSAGE}");
        }
        Ok(start_session::<AntigravityDialect>(SessionSetup {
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
#[path = "../tests/unit/antigravity_provider_tests.rs"]
mod tests;
