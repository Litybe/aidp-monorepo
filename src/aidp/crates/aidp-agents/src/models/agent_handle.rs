use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;

use crate::handle::AgentControl;
use crate::models::enums::agent_error::AgentError;
use crate::models::enums::agent_event::AgentEvent;
use crate::models::enums::exit_reason::ExitReason;
use crate::models::question_answer::QuestionAnswer;
use crate::models::user_message::UserMessage;

/// A running agent: its event stream plus its controls.
pub struct AgentHandle {
    events: Receiver<AgentEvent>,
    control: Arc<dyn AgentControl>,
}

impl AgentHandle {
    /// Builds a handle from a provider's channel and controls.
    pub fn new(events: Receiver<AgentEvent>, control: Box<dyn AgentControl>) -> Self {
        Self {
            events,
            control: Arc::from(control),
        }
    }

    /// Splits the handle into its event stream and its shared controls, so the controls can be
    /// used from several threads while one thread reads the events.
    pub fn into_parts(self) -> (Receiver<AgentEvent>, Arc<dyn AgentControl>) {
        (self.events, self.control)
    }

    /// The stream of events, ending with `AgentEvent::Exited`.
    pub fn events(&self) -> &Receiver<AgentEvent> {
        &self.events
    }

    /// Hands the event stream to its single consumer; `events()` is then a closed channel.
    pub fn take_events(&mut self) -> Receiver<AgentEvent> {
        std::mem::replace(&mut self.events, mpsc::channel().1)
    }

    /// Asks the agent to stop.
    pub fn cancel(&self) -> Result<(), AgentError> {
        self.control.cancel()
    }

    /// Answers a pending permission request.
    pub fn reply_permission(&self, id: &str, allow: bool) -> Result<(), AgentError> {
        self.control.reply_permission(id, allow)
    }

    /// Blocks until the agent ends.
    pub fn wait(&self) -> Result<ExitReason, AgentError> {
        self.control.wait()
    }

    /// Sends a follow-up user message.
    pub fn send_message(&self, message: &UserMessage) -> Result<(), AgentError> {
        self.control.send_message(message)
    }

    /// Answers the question the agent waits on.
    pub fn answer_question(&self, answer: &QuestionAnswer) -> Result<(), AgentError> {
        self.control.answer_question(answer)
    }

    /// Interrupts the current turn, keeping the session.
    pub fn interrupt(&self) -> Result<(), AgentError> {
        self.control.interrupt()
    }

    /// Ends the agent's input.
    pub fn close_input(&self) -> Result<(), AgentError> {
        self.control.close_input()
    }
}

#[cfg(test)]
#[path = "../../tests/unit/agent_handle_tests.rs"]
mod tests;
