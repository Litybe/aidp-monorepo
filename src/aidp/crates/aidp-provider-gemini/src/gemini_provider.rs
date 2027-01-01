//! Gemini CLI provider: what the shared CLI provider does the Gemini way.

use aidp_provider_stdio::models::constants::child_process;
use std::path::PathBuf;
use std::time::Duration;

use aidp_agents::{
    models::{agent_handle::AgentHandle, enums::agent_error::AgentError},
    AgentProvider, InteractiveRequest,
};
use aidp_api_types::ModelChoice;
use aidp_provider_stdio::cli_provider::CliDescriptor;
use aidp_provider_stdio::models::launch_policy::LaunchPolicy;
use aidp_provider_stdio::{start_session, SessionSetup};

use crate::gemini_catalog::{gemini_catalog, list_models};
use crate::gemini_program::gemini_program;
use crate::gemini_turns::GeminiDialect;
use crate::models::constants::gemini_launch::{
    DISPLAY_NAME, LAUNCH_POLICY, MODEL_FLAG, RESERVED_ENV_PREFIXES, RESUME_FLAG,
};
use crate::models::constants::gemini_messages::{
    INVALID_SESSION_ID, LIST_MODELS_FAILED, UNENFORCED_LOG_MESSAGE,
};
use crate::models::constants::gemini_quota::QUOTA_MARKERS;
use crate::models::gemini_provider::GeminiCli;
use crate::models::GeminiProvider;

impl CliDescriptor for GeminiCli {
    const DISPLAY_NAME: &'static str = DISPLAY_NAME;
    const STARTUP_TIMEOUT: Duration = child_process::STARTUP_TIMEOUT;
    const INACTIVITY_TIMEOUT: Duration = child_process::INACTIVITY_TIMEOUT;
    const RESERVED_ENV_PREFIXES: &'static [&'static str] = &RESERVED_ENV_PREFIXES;
    const QUOTA_MARKERS: &'static [&'static str] = QUOTA_MARKERS;
    const RESUME_FLAG: &'static str = RESUME_FLAG;
    const INVALID_SESSION_ID: &'static str = INVALID_SESSION_ID;
    const UNENFORCED_LOG_MESSAGE: &'static str = UNENFORCED_LOG_MESSAGE;
    const LAUNCH_POLICY: LaunchPolicy = LAUNCH_POLICY;

    fn resolve_program(program: &str, pinned: bool) -> Result<PathBuf, AgentError> {
        gemini_program(program, pinned)
    }

    /// The catalog with what `gemini --list-models` printed; the first call starts that run in the background.
    fn models(provider: &GeminiProvider) -> Vec<ModelChoice> {
        let listed = provider.cli.listing.listed_or_start(
            LIST_MODELS_FAILED,
            || Ok((provider.executable()?, provider.provider_env()?)),
            list_models,
        );
        gemini_catalog(&provider.entry, &listed)
    }

    fn refresh_models(provider: &GeminiProvider) -> Result<(), AgentError> {
        let env: Vec<(String, String)> = provider.provider_env()?.into_iter().collect();
        let models = list_models(&provider.executable()?, &env)
            .ok_or_else(|| AgentError::Spawn(LIST_MODELS_FAILED.to_string()))?;
        provider.cli.listing.store(models);
        Ok(())
    }

    fn model_args(_provider: &GeminiProvider, request: &InteractiveRequest) -> Vec<String> {
        match request.model.as_deref().filter(|model| !model.is_empty()) {
            Some(model) => vec![MODEL_FLAG.to_string(), model.to_string()],
            None => Vec::new(),
        }
    }

    fn launch(_provider: &GeminiProvider, setup: SessionSetup) -> Result<AgentHandle, AgentError> {
        Ok(start_session::<GeminiDialect>(setup))
    }
}

#[cfg(test)]
#[path = "../tests/unit/gemini_provider_tests.rs"]
mod tests;
