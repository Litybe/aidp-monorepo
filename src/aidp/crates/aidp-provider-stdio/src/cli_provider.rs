//! The one [`AgentProvider`] of the CLIs that run one process per message: a [`CliDescriptor`] says
//! what each does differently.

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use aidp_agents::models::model_map::ModelMap;
use aidp_agents::{
    models::{
        agent_handle::AgentHandle, agent_spec::AgentSpec, enums::agent_error::AgentError,
        token_usage::TokenUsage,
    },
    AgentProvider, Capabilities, ExternalSession, ExternalSessionSummary, InteractiveCommand,
    InteractiveRequest, OwnedSession, ProviderEntry, ProviderLayout, QuotaReport,
    QuotaSubscription, VoiceSupport,
};
use aidp_api_types::ModelChoice;
use aidp_api_types::SubagentUsage;
use aidp_core::process_runner::ProcessRunner;

use crate::launch::{check_launch, is_reserved_env, launch_env, unenforced_restrictions};
use crate::models::cli_provider::CliProvider;
use crate::models::launch_policy::LaunchPolicy;
use crate::SessionSetup;

/// What one CLI does its own way; a default is what a CLI without the feature does.
pub trait CliDescriptor: Default + Send + Sync + Sized + 'static {
    const DISPLAY_NAME: &'static str;
    const STARTUP_TIMEOUT: Duration;
    const INACTIVITY_TIMEOUT: Duration;
    const RESERVED_ENV_PREFIXES: &'static [&'static str];
    const QUOTA_MARKERS: &'static [&'static str];
    const RESUME_FLAG: &'static str;
    const INVALID_SESSION_ID: &'static str;
    const UNENFORCED_LOG_MESSAGE: &'static str;
    const LAUNCH_POLICY: LaunchPolicy;

    /// The executable of `program`, `pinned` when the entry names it.
    fn resolve_program(program: &str, pinned: bool) -> Result<PathBuf, AgentError>;

    /// The models a new session may pick.
    fn models(provider: &CliProvider<Self>) -> Vec<ModelChoice>;

    /// Reads the models again from the CLI.
    fn refresh_models(provider: &CliProvider<Self>) -> Result<(), AgentError>;

    /// The model and effort flags of an interactive session.
    fn model_args(provider: &CliProvider<Self>, request: &InteractiveRequest) -> Vec<String>;

    /// Runs the session of a checked launch.
    fn launch(provider: &CliProvider<Self>, setup: SessionSetup)
        -> Result<AgentHandle, AgentError>;

    /// Completes `spec` before it is checked and launched.
    fn prepare(_provider: &CliProvider<Self>, _spec: &mut AgentSpec) {}

    fn is_session_id(session_id: &str) -> bool {
        aidp_agents::identifier::is_safe_identifier(session_id)
    }

    fn images() -> bool {
        false
    }

    /// Tokens at the entry's `prices`; a model the entry does not list is unknown, not free.
    fn cost_usd(
        provider: &CliProvider<Self>,
        model: Option<&str>,
        usage: &TokenUsage,
        _reported: Option<f64>,
    ) -> Option<f64> {
        aidp_agents::models::model_price::priced_by_entry(&provider.entry, model, usage)
    }

    fn launched_model(
        _provider: &CliProvider<Self>,
        _model: Option<&str>,
        _effort: Option<&str>,
    ) -> Option<String> {
        None
    }

    fn on_subscription(_provider: &CliProvider<Self>) -> bool {
        false
    }

    fn own_subscription(_provider: &CliProvider<Self>) -> bool {
        false
    }

    fn quota(
        _provider: &CliProvider<Self>,
        _known: Option<&QuotaSubscription>,
    ) -> Option<QuotaReport> {
        None
    }

    fn quota_source_key(_provider: &CliProvider<Self>) -> Option<String> {
        None
    }

    fn voice() -> Option<VoiceSupport> {
        None
    }

    fn list_external_sessions(_project_path: &str) -> Vec<ExternalSession> {
        Vec::new()
    }

    fn list_all_external_sessions() -> Vec<ExternalSessionSummary> {
        Vec::new()
    }

    fn layout() -> ProviderLayout {
        ProviderLayout::default()
    }

    fn subagent_usages(
        _provider: &CliProvider<Self>,
        _parent_session_id: &str,
    ) -> Vec<SubagentUsage> {
        Vec::new()
    }

    fn subagent_transcript(_requested: &str) -> Option<String> {
        None
    }

    fn model_map() -> Option<ModelMap> {
        None
    }

    fn archived_sessions(
        _provider: &CliProvider<Self>,
        _session_ids: &[String],
    ) -> HashMap<String, bool> {
        HashMap::new()
    }
}

impl<D: CliDescriptor> CliProvider<D> {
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
            startup_timeout: D::STARTUP_TIMEOUT,
            inactivity_timeout: D::INACTIVITY_TIMEOUT,
            cli: D::default(),
        }
    }

    /// The same provider with its own startup and inactivity timeouts.
    pub fn with_timeouts(mut self, startup: Duration, inactivity: Duration) -> Self {
        self.startup_timeout = startup;
        self.inactivity_timeout = inactivity;
        self
    }

    /// The environment of the entry for this launch: `env` plus the `env_from` variables read now.
    pub fn provider_env(&self) -> Result<BTreeMap<String, String>, AgentError> {
        self.entry
            .resolved_env(&self.id, |name| std::env::var(name).ok())
    }
}

impl<D: CliDescriptor> AgentProvider for CliProvider<D> {
    fn id(&self) -> &str {
        &self.id
    }

    fn display_name(&self) -> String {
        D::DISPLAY_NAME.to_string()
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities {
            resume: true,
            fork: false,
            images: D::images(),
        }
    }

    fn cost_usd(
        &self,
        model: Option<&str>,
        usage: &TokenUsage,
        reported: Option<f64>,
    ) -> Option<f64> {
        D::cost_usd(self, model, usage, reported)
    }

    fn on_subscription(&self) -> bool {
        D::on_subscription(self)
    }

    fn own_subscription(&self) -> bool {
        D::own_subscription(self)
    }

    fn quota_markers(&self) -> &'static [&'static str] {
        D::QUOTA_MARKERS
    }

    fn reserved_env(&self, name: &str) -> bool {
        is_reserved_env(D::RESERVED_ENV_PREFIXES, name)
    }

    fn validate_spec(&self, spec: &AgentSpec) -> Result<(), AgentError> {
        self.provider_env()?;
        check_launch(spec, self.entry.unenforced_rules, &D::LAUNCH_POLICY)
    }

    fn unenforced_restrictions(&self, spec: &AgentSpec) -> Vec<String> {
        unenforced_restrictions(spec, &D::LAUNCH_POLICY)
    }

    fn validate_session_id(&self, session_id: &str) -> Result<(), AgentError> {
        if D::is_session_id(session_id) {
            return Ok(());
        }
        Err(AgentError::Config(D::INVALID_SESSION_ID.to_string()))
    }

    fn models(&self) -> Vec<ModelChoice> {
        D::models(self)
    }

    fn refresh_models(&self) -> Result<(), AgentError> {
        D::refresh_models(self)
    }

    fn launched_model(&self, model: Option<&str>, effort: Option<&str>) -> Option<String> {
        D::launched_model(self, model, effort)
    }

    fn executable(&self) -> Result<PathBuf, AgentError> {
        D::resolve_program(&self.program, self.entry.program.is_some())
    }

    fn list_external_sessions(
        &self,
        project_path: &str,
        _owned: &[OwnedSession],
    ) -> Vec<ExternalSession> {
        D::list_external_sessions(project_path)
    }

    fn list_all_external_sessions(&self, _owned: &[OwnedSession]) -> Vec<ExternalSessionSummary> {
        D::list_all_external_sessions()
    }

    fn archived_sessions(&self, session_ids: &[String]) -> HashMap<String, bool> {
        D::archived_sessions(self, session_ids)
    }

    fn voice(&self) -> Option<VoiceSupport> {
        D::voice()
    }

    fn quota(&self, known: Option<&QuotaSubscription>) -> Option<QuotaReport> {
        D::quota(self, known)
    }

    fn quota_source_key(&self) -> Option<String> {
        D::quota_source_key(self)
    }

    fn layout(&self) -> ProviderLayout {
        D::layout()
    }

    fn subagent_usages(&self, parent_session_id: &str) -> Vec<SubagentUsage> {
        D::subagent_usages(self, parent_session_id)
    }

    fn subagent_transcript(&self, requested: &str) -> Option<String> {
        D::subagent_transcript(requested)
    }

    fn model_map(&self) -> Option<ModelMap> {
        D::model_map()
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
                args.extend([D::RESUME_FLAG.to_string(), id.to_string()]);
                session_id = Some(id.to_string());
            }
        }
        args.extend(D::model_args(self, request));
        args.extend(request.extra_args.iter().cloned());
        let program = self.executable()?.to_string_lossy().into_owned();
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
        D::prepare(self, &mut spec);
        check_launch(&spec, self.entry.unenforced_rules, &D::LAUNCH_POLICY)?;
        let program = self.executable()?;
        let (env, secrets) = launch_env(&spec, self.provider_env()?, D::RESERVED_ENV_PREFIXES);
        let unenforced = unenforced_restrictions(&spec, &D::LAUNCH_POLICY);
        if !unenforced.is_empty() {
            tracing::warn!(rules = ?unenforced, "{}", D::UNENFORCED_LOG_MESSAGE);
        }
        D::launch(
            self,
            SessionSetup {
                runner: self.runner.clone(),
                program,
                fixed_args: self.entry.args.clone(),
                spec,
                env,
                secrets,
                startup_timeout: self.startup_timeout,
                inactivity_timeout: self.inactivity_timeout,
            },
        )
    }
}
