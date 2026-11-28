use crate::models::enums::agent_error::AgentError;
use crate::models::enums::exit_reason::ExitReason;
use crate::models::question_answer::QuestionAnswer;
use crate::models::user_message::UserMessage;

/// Provider-side controls of a running agent.
///
/// Every input operation defaults to [`AgentError::UnsupportedControl`]: a provider implements
/// the ones its agent can take while it runs.
pub trait AgentControl: Send + Sync {
    /// Asks the agent to stop.
    fn cancel(&self) -> Result<(), AgentError>;

    /// Answers a pending permission request.
    fn reply_permission(&self, id: &str, allow: bool) -> Result<(), AgentError>;

    /// Blocks until the agent ends.
    fn wait(&self) -> Result<ExitReason, AgentError>;

    /// Sends a follow-up user message to the running agent.
    fn send_message(&self, _message: &UserMessage) -> Result<(), AgentError> {
        Err(AgentError::UnsupportedControl)
    }

    /// Answers the question the agent is waiting on.
    fn answer_question(&self, _answer: &QuestionAnswer) -> Result<(), AgentError> {
        Err(AgentError::UnsupportedControl)
    }

    /// Interrupts the current turn without ending the session.
    fn interrupt(&self) -> Result<(), AgentError> {
        Err(AgentError::UnsupportedControl)
    }

    /// Ends the agent's input: no further message will be sent.
    fn close_input(&self) -> Result<(), AgentError> {
        Err(AgentError::UnsupportedControl)
    }
}

pub use crate::models::agent_handle::AgentHandle;
