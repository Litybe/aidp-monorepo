use std::path::Path;
use std::process::Command;

use crate::handle::AgentHandle;
use crate::models::agent_spec::AgentSpec;
use crate::models::capabilities::Capabilities;
use crate::models::constants::session::{INVALID_SESSION_ID, MAX_SESSION_ID_CHARS};
use crate::models::enums::agent_error::AgentError;

/// True for a session id that is safe in a command line: letters, digits, `.`, `_` and `-`,
/// led by a letter or a digit, at most [`MAX_SESSION_ID_CHARS`] long.
pub fn is_safe_session_id(id: &str) -> bool {
    let mut characters = id.chars();
    let leads = characters
        .next()
        .is_some_and(|first| first.is_ascii_alphanumeric());
    leads
        && id.len() <= MAX_SESSION_ID_CHARS
        && characters.all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '.' | '_' | '-')
        })
}

/// A backend able to run one agent and stream its events.
pub trait AgentProvider: Send + Sync {
    /// Stable provider id, such as `claude`.
    fn id(&self) -> &str;

    /// Features this provider supports.
    fn capabilities(&self) -> Capabilities;

    /// Starts the agent and returns its event stream and controls.
    fn start(&self, spec: AgentSpec) -> Result<AgentHandle, AgentError>;

    /// Refuses a stored session id this provider cannot resume; any safe identifier by default.
    fn validate_session_id(&self, id: &str) -> Result<(), AgentError> {
        if is_safe_session_id(id) {
            Ok(())
        } else {
            Err(AgentError::InvalidSessionId(INVALID_SESSION_ID.to_string()))
        }
    }

    /// True when sessions of this provider draw on the user's subscription.
    fn on_subscription(&self) -> bool {
        false
    }

    /// True when the session id is published under the `claudeSessionId` key existing clients read.
    fn legacy_session_key(&self) -> bool {
        false
    }

    /// The command that checks whether the user is logged in, when the provider has one.
    fn login_probe(&self) -> Option<Command> {
        None
    }

    /// The id of a session of this provider's own tooling found under `home` for the project at
    /// `project_path`, to resume it here; unsupported by default.
    fn find_external_session(
        &self,
        _home: &Path,
        _project_path: &str,
        _id: &str,
    ) -> Result<String, AgentError> {
        Err(AgentError::UnsupportedExternalSession)
    }
}

#[cfg(test)]
#[path = "../tests/unit/provider_tests.rs"]
mod tests;
