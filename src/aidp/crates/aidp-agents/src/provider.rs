use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Command;

use crate::models::agent_handle::AgentHandle;
use crate::models::agent_spec::AgentSpec;
use crate::models::capabilities::Capabilities;
use crate::models::completion_request::CompletionRequest;
use crate::models::constants::routing::GENERIC_QUOTA_MARKERS;
use crate::models::enums::agent_error::AgentError;
use crate::models::external_session::ExternalSession;
use crate::models::external_session_summary::ExternalSessionSummary;
use crate::models::interactive_command::InteractiveCommand;
use crate::models::interactive_request::InteractiveRequest;
use crate::models::model_map::ModelMap;
use crate::models::owned_session::OwnedSession;
use crate::models::probe_command::ProbeCommand;
use crate::models::provider_layout::ProviderLayout;
use crate::models::provider_quota::QuotaReport;
use crate::models::quota_subscription::QuotaSubscription;
use crate::models::token_usage::TokenUsage;
use crate::models::voice_support::{VoiceSetupReport, VoiceSupport};
use crate::routing::has_quota_marker;
use aidp_api_types::{ModelChoice, SubagentUsage};

/// A backend able to run one agent and stream its events.
pub trait AgentProvider: Send + Sync {
    /// Stable provider id, such as `claude`.
    fn id(&self) -> &str;

    /// Name shown to users in prompts it hosts.
    fn display_name(&self) -> String {
        self.id().to_string()
    }

    /// Features this provider supports.
    fn capabilities(&self) -> Capabilities;

    /// The models a new session of this provider may pick, each with the efforts it accepts.
    fn models(&self) -> Vec<ModelChoice> {
        Vec::new()
    }

    /// Reads the models again from their source, past every cache; on an error the known ones stay.
    fn refresh_models(&self) -> Result<(), AgentError> {
        Ok(())
    }

    /// The model id a launch of `model` with `effort` really runs, when the provider rewrites it (a slug
    /// that fuses both); none when it runs `model` as given. The session records it so its cost is priced.
    fn launched_model(&self, _model: Option<&str>, _effort: Option<&str>) -> Option<String> {
        None
    }

    /// True when this provider's launches draw on a subscription whose rate-limit windows it reports.
    fn on_subscription(&self) -> bool {
        false
    }

    /// True when this provider's subscription is an account of its own, not the one the host's login shares.
    fn own_subscription(&self) -> bool {
        false
    }

    /// Lowercase fragments, beyond the generic ones, of this provider's quota or rate-limit failures.
    fn quota_markers(&self) -> &'static [&'static str] {
        &[]
    }

    /// True when `text`, the error a launch ended with, reports an exhausted quota or rate limit.
    fn is_quota_failure(&self, text: &str) -> bool {
        has_quota_marker(text, &GENERIC_QUOTA_MARKERS)
            || has_quota_marker(text, self.quota_markers())
    }

    /// True when `name` picks this provider's account or endpoint: only its entry may set it, never a launch request.
    fn reserved_env(&self, _name: &str) -> bool {
        false
    }

    /// Refuses a spec the provider cannot run, before anything is queued or spawned.
    fn validate_spec(&self, _spec: &AgentSpec) -> Result<(), AgentError> {
        Ok(())
    }

    /// Refuses a session id the provider could not resume.
    fn validate_session_id(&self, _session_id: &str) -> Result<(), AgentError> {
        Ok(())
    }

    /// The id of a session this provider ran outside the gateway, for `project_path`.
    fn find_session(&self, _project_path: &str, _session_id: &str) -> Result<String, AgentError> {
        Err(AgentError::UnsupportedControl)
    }

    /// The sessions this provider stored outside the gateway for `project_path`, newest first; `owned` are the registry rows of this provider only.
    fn list_external_sessions(
        &self,
        _project_path: &str,
        _owned: &[OwnedSession],
    ) -> Vec<ExternalSession> {
        Vec::new()
    }

    /// Every interactive session this provider stored outside the gateway, newest first; `owned` are the registry rows of this provider only.
    fn list_all_external_sessions(&self, _owned: &[OwnedSession]) -> Vec<ExternalSessionSummary> {
        Vec::new()
    }

    /// Whether the CLI archived each of `session_ids`; a session it does not know is absent, all of them when it cannot tell.
    fn archived_sessions(&self, _session_ids: &[String]) -> HashMap<String, bool> {
        HashMap::new()
    }

    /// The past conversation of session `session_id` that ran in `cwd` outside the gateway, as neutral session-event JSON, oldest first.
    fn session_history(
        &self,
        _cwd: &str,
        _session_id: &str,
    ) -> Result<Vec<serde_json::Value>, AgentError> {
        Ok(Vec::new())
    }

    /// Usage and estimated cost of the direct child sub-agents of session `parent_session_id`.
    fn subagent_usages(&self, _parent_session_id: &str) -> Vec<SubagentUsage> {
        Vec::new()
    }

    /// The sub-agent transcript at `requested`, `None` when this provider keeps no such file.
    fn subagent_transcript(&self, _requested: &str) -> Option<String> {
        None
    }

    /// The delegation options of this provider's CLI; `None` when it has none.
    fn model_map(&self) -> Option<ModelMap> {
        None
    }

    /// The command that opens an interactive session of this provider, new or resumed.
    fn interactive_command(
        &self,
        _request: &InteractiveRequest,
    ) -> Result<InteractiveCommand, AgentError> {
        Err(AgentError::Unsupported(self.id().to_string()))
    }

    /// The executable a launch of this provider runs, resolved as a launch does.
    fn executable(&self) -> Result<PathBuf, AgentError> {
        Err(AgentError::Unsupported(self.id().to_string()))
    }

    /// The restrictions of `spec` this provider launches without enforcing, one line each; the host records them as session warnings.
    fn unenforced_restrictions(&self, _spec: &AgentSpec) -> Vec<String> {
        Vec::new()
    }

    /// The command whose success and output tell whether the user is logged in, when it has one.
    fn login_probe_command(&self) -> Option<ProbeCommand> {
        None
    }

    /// The command that serves this provider's remote control for `work_dir`, named `name`.
    fn remote_control_command(&self, _name: &str, _work_dir: &str) -> Result<Command, AgentError> {
        Err(AgentError::Unsupported(self.id().to_string()))
    }

    /// The remote-control URL announced on one output line, if any.
    fn remote_control_url(&self, _line: &str) -> Option<String> {
        None
    }

    /// Repository-relative patterns copied from a checkout into each new worktree.
    fn workspace_files(&self) -> Vec<String> {
        Vec::new()
    }

    /// The directory the provider keeps its own files in, inside a repository or worktree.
    fn workspace_dir(&self) -> Option<String> {
        None
    }

    /// Where this provider keeps agents, commands, skills, settings and transcripts under the user home.
    fn layout(&self) -> ProviderLayout {
        ProviderLayout::default()
    }

    /// The quota this provider reports about itself, read now (blocking); `None` when it has no quota source.
    /// `known` is the last subscription usage held, for a source whose values are ambiguous alone.
    fn quota(&self, _known: Option<&QuotaSubscription>) -> Option<QuotaReport> {
        None
    }

    /// What tells apart the quota sources of providers of the same kind; `None` when they share one.
    fn quota_source_key(&self) -> Option<String> {
        None
    }

    /// The native voice dictation of this provider's CLI; `None` when it has none.
    fn voice(&self) -> Option<VoiceSupport> {
        None
    }

    /// Configures the CLI's voice dictation (writes files under the user home); `AgentError::Config` when it would overwrite a choice of the user.
    fn setup_voice(&self) -> Result<VoiceSetupReport, AgentError> {
        Err(AgentError::UnsupportedControl)
    }

    /// The cost in USD of `usage` on `model`, which the provider owns: `reported` is the cost the
    /// agent itself announced, if any. `None` when the provider cannot tell. By default a provider that
    /// prices nothing itself keeps the cost its agent announced.
    fn cost_usd(
        &self,
        _model: Option<&str>,
        _usage: &TokenUsage,
        reported: Option<f64>,
    ) -> Option<f64> {
        reported
    }

    /// Runs one prompt to completion and returns the reply text.
    fn complete(&self, _request: &CompletionRequest) -> Result<String, AgentError> {
        Err(AgentError::Unsupported(self.id().to_string()))
    }

    /// Starts the agent and returns its event stream and controls; the first message follows through `send_prompt`.
    fn start(&self, spec: AgentSpec) -> Result<AgentHandle, AgentError>;
}
