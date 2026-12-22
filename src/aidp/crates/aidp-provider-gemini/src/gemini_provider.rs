//! Gemini CLI provider: command-line construction and stream-json events over a [`ProcessRunner`].

use std::collections::BTreeMap;
use std::sync::atomic::Ordering;
use std::sync::mpsc;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use aidp_agents::{
    AgentError, AgentHandle, AgentProvider, AgentSpec, Capabilities, InteractiveCommand,
    InteractiveRequest, ModelChoice, ProviderEntry,
};
use aidp_core::process_runner::ProcessRunner;

use crate::gemini_catalog::{gemini_catalog, list_models};
use crate::gemini_launch::{unenforced_restrictions, validate_launch};
use crate::gemini_program::gemini_program;
use crate::models::constants::gemini_launch::{
    DISPLAY_NAME, INACTIVITY_TIMEOUT, MODEL_FLAG, RESERVED_ENV_PREFIXES, RESUME_FLAG,
    STARTUP_TIMEOUT,
};
use crate::models::constants::gemini_messages::{INVALID_SESSION_ID, UNENFORCED_LOG_MESSAGE};
use crate::models::constants::gemini_quota::QUOTA_MARKERS;
use crate::models::exit_signal::ExitSignal;
pub use crate::models::GeminiProvider;
use crate::models::{GeminiControl, GeminiSession};

impl GeminiProvider {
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

fn is_reserved_env(name: &str) -> bool {
    let upper = name.to_ascii_uppercase();
    RESERVED_ENV_PREFIXES
        .iter()
        .any(|prefix| upper.starts_with(prefix))
}

impl AgentProvider for GeminiProvider {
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
            structured_output: true,
            resume: true,
            cost_reporting: false,
            fork: false,
            images: false,
        }
    }

    fn quota_markers(&self) -> &'static [&'static str] {
        QUOTA_MARKERS
    }

    fn reserved_env(&self, name: &str) -> bool {
        is_reserved_env(name)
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
        gemini_program(&self.program, self.entry.program.is_some())
    }

    /// The catalog with what `gemini --list-models` printed; the first call starts that run in the background.
    fn models(&self) -> Vec<ModelChoice> {
        if !self.listing_started.swap(true, Ordering::SeqCst) {
            if let (Ok(program), Ok(env)) = (self.executable(), self.provider_env()) {
                let listed = Arc::clone(&self.listed_models);
                let env: Vec<(String, String)> = env.into_iter().collect();
                std::thread::spawn(move || {
                    if let Some(models) = list_models(&program, &env) {
                        *aidp_core::sync::lock(&listed) = models;
                    }
                });
            }
        }
        let listed = aidp_core::sync::lock(&self.listed_models).clone();
        gemini_catalog(&self.entry, &listed)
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
        if let Some(model) = request.model.as_deref().filter(|model| !model.is_empty()) {
            args.extend([MODEL_FLAG.to_string(), model.to_string()]);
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
            session_id,
        })
    }

    /// Starts a session with no process: each message, the first through `send_prompt`, runs the CLI once.
    fn start(&self, spec: AgentSpec) -> Result<AgentHandle, AgentError> {
        validate_launch(&spec, self.entry.unenforced_rules)?;
        let program = gemini_program(&self.program, self.entry.program.is_some())?;
        let mut env = spec.env.clone();
        env.retain(|name, _| !is_reserved_env(name));
        let provider_env = self.provider_env()?;
        let secrets = aidp_agents::redact::secret_values(&provider_env);
        env.extend(provider_env);
        let unenforced = unenforced_restrictions(&spec);
        if !unenforced.is_empty() {
            tracing::warn!(rules = ?unenforced, "{UNENFORCED_LOG_MESSAGE}");
        }
        let (events, receiver) = mpsc::channel();
        let session = Arc::new(GeminiSession {
            runner: self.runner.clone(),
            program,
            fixed_args: self.entry.args.clone(),
            spec,
            env,
            events,
            state: Mutex::default(),
            changed: Condvar::new(),
            child: Mutex::new(None),
            exit: ExitSignal::default(),
            secrets,
            startup_timeout: self.startup_timeout,
            inactivity_timeout: self.inactivity_timeout,
        });
        Ok(AgentHandle::new(
            receiver,
            Box::new(GeminiControl { session }),
        ))
    }
}

#[cfg(test)]
#[path = "../tests/unit/gemini_provider_tests.rs"]
mod tests;
