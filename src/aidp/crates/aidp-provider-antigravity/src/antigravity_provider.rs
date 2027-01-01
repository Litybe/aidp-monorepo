//! Antigravity CLI provider: what the shared CLI provider does the Antigravity way.

use aidp_provider_stdio::models::constants::child_process;
use std::path::PathBuf;
use std::time::Duration;

use aidp_util::names::{GEMINI_DIR, SKILLS_DIR};

use aidp_agents::models::constants::mcp::ANTIGRAVITY_CONFIG_FILE;
use aidp_agents::models::enums::layout_base::LayoutBase;
use aidp_agents::models::layout_path::LayoutPath;
use aidp_agents::{
    models::{agent_handle::AgentHandle, agent_spec::AgentSpec, enums::agent_error::AgentError},
    AgentProvider, ExternalSession, ExternalSessionSummary, InteractiveRequest, ProviderLayout,
};
use aidp_api_types::ModelChoice;
use aidp_provider_stdio::cli_provider::CliDescriptor;
use aidp_provider_stdio::models::launch_policy::LaunchPolicy;
use aidp_provider_stdio::{start_session, SessionSetup};

use crate::antigravity_catalog::{antigravity_catalog, launch_slug, list_models};
use crate::antigravity_program::antigravity_program;
use crate::antigravity_turns::AntigravityDialect;
use crate::models::antigravity_provider::AntigravityCli;
use crate::models::constants::antigravity_launch::{
    CONFIG_DIR, CONVERSATION_FLAG, DISPLAY_NAME, INSTRUCTIONS_FILE, LAUNCH_POLICY, MODEL_FLAG,
    RESERVED_ENV_PREFIXES,
};
use crate::models::constants::antigravity_messages::{
    INVALID_SESSION_ID, LIST_MODELS_FAILED, UNENFORCED_LOG_MESSAGE,
};
use crate::models::constants::antigravity_quota::QUOTA_MARKERS;
use crate::models::AntigravityProvider;

/// Where Antigravity keeps its files, all under `~/.gemini`.
pub fn antigravity_layout() -> ProviderLayout {
    let home = |parts| LayoutPath {
        base: LayoutBase::Home,
        parts,
    };
    ProviderLayout {
        agents_file: Some(home(&[GEMINI_DIR, INSTRUCTIONS_FILE])),
        mcp_config: Some(home(&[GEMINI_DIR, CONFIG_DIR, ANTIGRAVITY_CONFIG_FILE])),
        skill_roots: vec![
            home(&[GEMINI_DIR, CONFIG_DIR, SKILLS_DIR]),
            home(&[GEMINI_DIR, SKILLS_DIR]),
        ],
        ..ProviderLayout::default()
    }
}

impl CliDescriptor for AntigravityCli {
    const DISPLAY_NAME: &'static str = DISPLAY_NAME;
    const STARTUP_TIMEOUT: Duration = child_process::STARTUP_TIMEOUT;
    const INACTIVITY_TIMEOUT: Duration = child_process::INACTIVITY_TIMEOUT;
    const RESERVED_ENV_PREFIXES: &'static [&'static str] = &RESERVED_ENV_PREFIXES;
    const QUOTA_MARKERS: &'static [&'static str] = QUOTA_MARKERS;
    const RESUME_FLAG: &'static str = CONVERSATION_FLAG;
    const INVALID_SESSION_ID: &'static str = INVALID_SESSION_ID;
    const UNENFORCED_LOG_MESSAGE: &'static str = UNENFORCED_LOG_MESSAGE;
    const LAUNCH_POLICY: LaunchPolicy = LAUNCH_POLICY;

    fn layout() -> ProviderLayout {
        antigravity_layout()
    }

    fn resolve_program(program: &str, pinned: bool) -> Result<PathBuf, AgentError> {
        antigravity_program(program, pinned)
    }

    /// The catalog with what `agy models` printed; the first call starts that run in the background.
    fn models(provider: &AntigravityProvider) -> Vec<ModelChoice> {
        let listed = provider.cli.listing.listed_or_start(
            LIST_MODELS_FAILED,
            || Ok((provider.executable()?, provider.provider_env()?)),
            list_models,
        );
        antigravity_catalog(&provider.entry, &listed)
    }

    fn refresh_models(provider: &AntigravityProvider) -> Result<(), AgentError> {
        let env: Vec<(String, String)> = provider.provider_env()?.into_iter().collect();
        let models = list_models(&provider.executable()?, &env)
            .ok_or_else(|| AgentError::Spawn(LIST_MODELS_FAILED.to_string()))?;
        provider.cli.listing.store(models);
        Ok(())
    }

    fn model_args(provider: &AntigravityProvider, request: &InteractiveRequest) -> Vec<String> {
        match launch_slug(
            &provider.models(),
            request.model.as_deref(),
            request.effort.as_deref(),
        ) {
            Some(slug) => vec![MODEL_FLAG.to_string(), slug],
            None => Vec::new(),
        }
    }

    fn prepare(provider: &AntigravityProvider, spec: &mut AgentSpec) {
        spec.model = launch_slug(
            &provider.models(),
            spec.model.as_deref(),
            spec.effort.as_deref(),
        );
    }

    fn launch(
        _provider: &AntigravityProvider,
        setup: SessionSetup,
    ) -> Result<AgentHandle, AgentError> {
        Ok(start_session::<AntigravityDialect>(setup))
    }

    fn launched_model(
        provider: &AntigravityProvider,
        model: Option<&str>,
        effort: Option<&str>,
    ) -> Option<String> {
        launch_slug(&provider.models(), model, effort).filter(|slug| Some(slug.as_str()) != model)
    }

    fn on_subscription(_provider: &AntigravityProvider) -> bool {
        true
    }

    fn own_subscription(_provider: &AntigravityProvider) -> bool {
        true
    }

    fn list_external_sessions(project_path: &str) -> Vec<ExternalSession> {
        aidp_util::paths::home_dir()
            .map(|home| crate::antigravity_sessions::list(&home, project_path))
            .unwrap_or_default()
    }

    fn list_all_external_sessions() -> Vec<ExternalSessionSummary> {
        aidp_util::paths::home_dir()
            .map(|home| crate::antigravity_sessions::list_all(&home))
            .unwrap_or_default()
    }

    /// Dictation is built into the CLI, bound to F5 with no configuration.
    fn voice() -> Option<aidp_agents::VoiceSupport> {
        Some(aidp_agents::VoiceSupport {
            key: "F5".to_string(),
            setup_needed: false,
        })
    }

    fn quota(
        provider: &AntigravityProvider,
        _known: Option<&aidp_agents::QuotaSubscription>,
    ) -> Option<aidp_agents::QuotaReport> {
        let read = || -> Result<_, AgentError> {
            let program = provider.executable()?;
            let env: Vec<_> = provider.provider_env()?.into_iter().collect();
            Ok(crate::antigravity_usage::read_usage(&program, &env))
        };
        Some(read().unwrap_or_else(|error| aidp_agents::QuotaReport::failed(error.to_string())))
    }
}

#[cfg(test)]
#[path = "../tests/unit/antigravity_provider_tests.rs"]
mod tests;
