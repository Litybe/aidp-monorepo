use std::sync::Arc;

use aidp_agents::AgentError;
use aidp_core::process_runner::ProcessRunner;

/// Looks a stored session up from its project path and id, returning the id the agent resumes.
pub type SessionFinder = Arc<dyn Fn(&str, &str) -> Result<String, AgentError> + Send + Sync>;

/// Runs the `claude` CLI through an injected [`ProcessRunner`]; `program` and `args` come from the providers config.
pub struct ClaudeCodeProvider {
    pub(crate) runner: Arc<dyn ProcessRunner>,
    pub(crate) program: String,
    pub(crate) args: Vec<String>,
    pub(crate) session_finder: Option<SessionFinder>,
}
