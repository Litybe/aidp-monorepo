use crate::models::agent_answer::AgentAnswer;
use crate::models::agent_image::AgentImage;
use crate::models::enums::agent_error::AgentError;
use crate::models::enums::exit_reason::ExitReason;

/// Provider-side controls of a running agent; the optional ones refuse with `UnsupportedControl`.
pub trait AgentControl: Send + Sync {
    /// Asks the agent to stop.
    fn cancel(&self) -> Result<(), AgentError>;

    /// Answers a pending permission request.
    fn reply_permission(&self, id: &str, allow: bool) -> Result<(), AgentError>;

    /// Blocks until the agent ends.
    fn wait(&self) -> Result<ExitReason, AgentError>;

    /// Sends a user message: `text` (empty for none) and `images`.
    fn send_message(&self, _text: &str, _images: &[AgentImage]) -> Result<(), AgentError> {
        Err(AgentError::UnsupportedControl)
    }

    /// Sends the session's first user message; a plain message unless the provider words it differently.
    fn send_prompt(&self, text: &str) -> Result<(), AgentError> {
        self.send_message(text, &[])
    }

    /// Interrupts the current turn, keeping the session alive.
    fn interrupt(&self) -> Result<(), AgentError> {
        Err(AgentError::UnsupportedControl)
    }

    /// Answers the pending question `id` with the answers given.
    fn answer_question(&self, _id: &str, _answers: &[AgentAnswer]) -> Result<(), AgentError> {
        Err(AgentError::UnsupportedControl)
    }

    /// Ends the agent's input: it finishes what it is doing and exits.
    fn close_input(&self) -> Result<(), AgentError> {
        Err(AgentError::UnsupportedControl)
    }
}

pub use crate::models::agent_handle::AgentHandle;
