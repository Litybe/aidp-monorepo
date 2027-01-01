//! Hermes CLI provider: what the shared CLI provider does the Hermes way.

use aidp_core::models::enums::ModelTier;
use aidp_provider_stdio::models::constants::child_process;
use aidp_util::names::{CONFIG_YAML_FILE, HERMES_APP_DIR, SKILLS_DIR};
use aidp_util::paths::HERMES_HOME_DIR;
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

use aidp_agents::models::enums::layout_base::LayoutBase;
use aidp_agents::models::layout_path::LayoutPath;
use aidp_agents::models::model_map::ModelMap;
use aidp_agents::{
    models::{agent_handle::AgentHandle, agent_spec::AgentSpec, enums::agent_error::AgentError},
    AgentProvider, InteractiveRequest, ProviderLayout,
};
use aidp_api_types::ModelChoice;
use aidp_api_types::SubagentUsage;
use aidp_provider_stdio::cli_provider::CliDescriptor;
use aidp_provider_stdio::models::launch_policy::LaunchPolicy;
use aidp_provider_stdio::{start_session, SessionSetup};

use crate::hermes_program::hermes_program;
use crate::hermes_turns::HermesDialect;
use crate::models::constants::hermes_acp::CATALOG_REFRESH_FAILED;
use crate::models::constants::hermes_cost::{
    ARCHIVE_READ_FAILED_MESSAGE, SUBAGENT_READ_FAILED_MESSAGE,
};
use crate::models::constants::hermes_launch::{
    DISPLAY_NAME, HERMES_EFFORTS, INACTIVITY_TIMEOUT, LAUNCH_POLICY, MODEL_FLAG, REASONING_FLAG,
    RESERVED_ENV_PREFIXES, RESUME_FLAG, SESSION_ENV,
};
use crate::models::constants::hermes_messages::{INVALID_SESSION_ID, UNENFORCED_LOG_MESSAGE};
use crate::models::constants::hermes_quota::QUOTA_MARKERS;
use crate::models::constants::hermes_usage::{ANTHROPIC_PROVIDER, SUBSCRIPTION_PROVIDERS};
use crate::models::enums::HermesTransport;
use crate::models::hermes_provider::HermesCli;
use crate::models::HermesProvider;

/// Where Hermes keeps its files: under `LOCALAPPDATA`, with older skills under the home.
pub fn hermes_layout() -> ProviderLayout {
    let local = |parts| LayoutPath {
        base: LayoutBase::LocalAppData,
        parts,
    };
    ProviderLayout {
        mcp_config: Some(local(&[HERMES_APP_DIR, CONFIG_YAML_FILE])),
        skill_roots: vec![
            LayoutPath {
                base: LayoutBase::Home,
                parts: &[HERMES_HOME_DIR, SKILLS_DIR],
            },
            local(&[HERMES_APP_DIR, SKILLS_DIR]),
        ],
        ..ProviderLayout::default()
    }
}

/// The catalog `hermes acp` reports (cached), `None` when Hermes cannot be probed.
fn acp_catalog(provider: &HermesProvider) -> Option<crate::models::AcpCatalog> {
    let program = provider.executable().ok()?;
    let env: Vec<_> = provider.provider_env().ok()?.into_iter().collect();
    crate::hermes_catalog::acp_catalog(&program, &env, provider.cli.probe)
}

/// `requested` when set, else the first catalog model, else the `medium` tier model of the entry.
fn model_or_default(provider: &HermesProvider, requested: Option<&str>) -> Option<String> {
    requested
        .filter(|model| !model.is_empty())
        .or_else(|| {
            provider
                .entry
                .catalog
                .first()
                .map(|choice| choice.id.as_str())
        })
        .or_else(|| {
            provider
                .entry
                .models
                .get(ModelTier::Medium.as_str())
                .map(String::as_str)
                .filter(|model| !model.trim().is_empty())
        })
        .map(str::to_string)
}

/// The effort a launch passes on; an unlisted model keeps a known one while `hermes acp` has not listed any.
fn launch_effort<'a>(
    provider: &HermesProvider,
    model: Option<&str>,
    requested: Option<&'a str>,
) -> Option<&'a str> {
    let unread = acp_catalog(provider).is_none();
    let choices = provider.models();
    aidp_agents::model_catalog::accepted_effort(&choices, model, requested).or_else(|| {
        requested.filter(|effort| {
            unread
                && HERMES_EFFORTS.contains(effort)
                && model.is_some_and(|model| choices.iter().all(|choice| choice.id != model))
        })
    })
}

impl CliDescriptor for HermesCli {
    const DISPLAY_NAME: &'static str = DISPLAY_NAME;
    const STARTUP_TIMEOUT: Duration = child_process::STARTUP_TIMEOUT;
    const INACTIVITY_TIMEOUT: Duration = INACTIVITY_TIMEOUT;
    const RESERVED_ENV_PREFIXES: &'static [&'static str] = &RESERVED_ENV_PREFIXES;
    const QUOTA_MARKERS: &'static [&'static str] = QUOTA_MARKERS;
    const RESUME_FLAG: &'static str = RESUME_FLAG;
    const INVALID_SESSION_ID: &'static str = INVALID_SESSION_ID;
    const UNENFORCED_LOG_MESSAGE: &'static str = UNENFORCED_LOG_MESSAGE;
    const LAUNCH_POLICY: LaunchPolicy = LAUNCH_POLICY;

    fn layout() -> ProviderLayout {
        hermes_layout()
    }

    fn resolve_program(program: &str, pinned: bool) -> Result<PathBuf, AgentError> {
        hermes_program(program, pinned)
    }

    fn is_session_id(session_id: &str) -> bool {
        crate::hermes_launch::is_hermes_session_id(session_id)
    }

    fn images() -> bool {
        HermesTransport::from_env() == HermesTransport::Acp
    }

    /// The cost the agent announced, else priced from the entry's `prices`; `None` when unpriced.
    fn cost_usd(
        provider: &HermesProvider,
        model: Option<&str>,
        usage: &aidp_agents::models::token_usage::TokenUsage,
        reported: Option<f64>,
    ) -> Option<f64> {
        reported.or_else(|| {
            aidp_agents::models::model_price::priced_by_entry(&provider.entry, model, usage)
        })
    }

    fn on_subscription(provider: &HermesProvider) -> bool {
        crate::hermes_usage::provider_flag(&provider.entry.args).is_some_and(|flag| {
            SUBSCRIPTION_PROVIDERS
                .iter()
                .any(|known| known.eq_ignore_ascii_case(flag))
        })
    }

    fn own_subscription(provider: &HermesProvider) -> bool {
        provider.on_subscription()
            && crate::hermes_usage::provider_flag(&provider.entry.args)
                .is_some_and(|flag| !flag.eq_ignore_ascii_case(ANTHROPIC_PROVIDER))
    }

    fn quota_source_key(provider: &HermesProvider) -> Option<String> {
        crate::hermes_usage::provider_flag(&provider.entry.args).map(str::to_string)
    }

    /// The models the entry maps, each with every reasoning level: Hermes reads its endpoint from its own config.
    fn models(provider: &HermesProvider) -> Vec<ModelChoice> {
        let mut choices =
            aidp_agents::model_catalog::entry_catalog(&provider.entry, Vec::new(), |model| {
                ModelChoice::new(model, &HERMES_EFFORTS)
            });
        if let Some(catalog) = acp_catalog(provider) {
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

    fn refresh_models(provider: &HermesProvider) -> Result<(), AgentError> {
        let program = provider.executable()?;
        let env = provider.provider_env()?;
        let home = crate::hermes_cost::hermes_home(|name| {
            env.get(name).cloned().or_else(|| std::env::var(name).ok())
        });
        let env: Vec<_> = env.into_iter().collect();
        let probe = provider.cli.probe;
        if crate::hermes_catalog::refresh_acp_catalog(&program, &env, home.as_deref(), probe) {
            return Ok(());
        }
        Err(AgentError::Spawn(CATALOG_REFRESH_FAILED.to_string()))
    }

    /// Priced with the entry's own `prices`, as the session that ran them is.
    fn subagent_usages(provider: &HermesProvider, parent_session_id: &str) -> Vec<SubagentUsage> {
        let Some(database) = crate::hermes_cost::state_db_path(|name| std::env::var(name).ok())
        else {
            return Vec::new();
        };
        let prices = &provider.entry.prices;
        crate::hermes_cost::subagent_usages(&database, parent_session_id, prices)
            .unwrap_or_else(|error| {
                tracing::warn!(parent = parent_session_id, %error, "{SUBAGENT_READ_FAILED_MESSAGE}");
                Vec::new()
            })
            .into_iter()
            .map(|row| SubagentUsage {
                id: row.id,
                model: row.model,
                started_at: row.started_at_ms,
                input_tokens: row.input_tokens,
                output_tokens: row.output_tokens,
                cache_read_tokens: row.cache_read_tokens,
                cache_write_tokens: row.cache_write_tokens,
                cost_usd: row.cost_usd,
            })
            .collect()
    }

    fn subagent_transcript(requested: &str) -> Option<String> {
        crate::hermes_config::read_transcript(requested)
    }

    fn model_map() -> Option<ModelMap> {
        let yaml = crate::hermes_config::read_config().unwrap_or_default();
        let (options, default_option) = crate::hermes_config::parse_model_map(&yaml);
        Some(ModelMap {
            options,
            default_option,
        })
    }

    fn archived_sessions(
        provider: &HermesProvider,
        session_ids: &[String],
    ) -> HashMap<String, bool> {
        let env = provider.provider_env().unwrap_or_else(|error| {
            tracing::warn!(%error, "{ARCHIVE_READ_FAILED_MESSAGE}");
            Default::default()
        });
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

    fn quota(
        provider: &HermesProvider,
        known: Option<&aidp_agents::QuotaSubscription>,
    ) -> Option<aidp_agents::QuotaReport> {
        let program = match provider.executable() {
            Ok(program) => program,
            Err(error) => return Some(aidp_agents::QuotaReport::failed(error.to_string())),
        };
        let env: Vec<_> = match provider.provider_env() {
            Ok(env) => env.into_iter().collect(),
            Err(error) => return Some(aidp_agents::QuotaReport::failed(error.to_string())),
        };
        let provider = crate::hermes_usage::provider_flag(&provider.entry.args);
        crate::hermes_usage::read_usage(&program, provider, &env, known)
    }

    fn model_args(provider: &HermesProvider, request: &InteractiveRequest) -> Vec<String> {
        let mut args = Vec::new();
        let model = model_or_default(provider, request.model.as_deref());
        if let Some(model) = &model {
            args.extend([MODEL_FLAG.to_string(), model.clone()]);
        }
        let requested = request.effort.as_deref();
        if let Some(effort) = launch_effort(provider, model.as_deref(), requested) {
            args.extend([REASONING_FLAG.to_string(), effort.to_string()]);
        }
        args
    }

    fn prepare(provider: &HermesProvider, spec: &mut AgentSpec) {
        spec.model = model_or_default(provider, spec.model.as_deref());
        spec.effort = launch_effort(provider, spec.model.as_deref(), spec.effort.as_deref())
            .map(str::to_string);
        spec.env
            .retain(|name, _| !SESSION_ENV.contains(&name.as_str()));
    }

    fn launch(
        provider: &HermesProvider,
        mut setup: SessionSetup,
    ) -> Result<AgentHandle, AgentError> {
        setup.secrets.extend(aidp_agents::redact::mcp_secret_values(
            setup.spec.mcp_hub.as_deref(),
        ));
        if HermesTransport::from_env() == HermesTransport::Acp {
            return crate::hermes_acp::start_acp(
                provider,
                setup.spec,
                setup.program,
                setup.env,
                setup.secrets,
            );
        }
        Ok(start_session::<HermesDialect>(setup))
    }
}

#[cfg(test)]
#[path = "../tests/unit/hermes_provider_tests.rs"]
mod tests;
