use crate::handle::AgentHandle;
use crate::models::agent_spec::AgentSpec;
use crate::models::capabilities::Capabilities;
use crate::models::enums::agent_error::AgentError;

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

    /// Starts the agent, sends `spec.prompt`, and returns its event stream and controls.
    fn start(&self, spec: AgentSpec) -> Result<AgentHandle, AgentError>;
}
