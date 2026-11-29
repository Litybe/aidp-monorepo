use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;

use crate::handle::AgentControl;
use crate::models::agent_answer::AgentAnswer;
use crate::models::agent_image::AgentImage;
use crate::models::enums::agent_error::AgentError;
use crate::models::enums::agent_event::AgentEvent;
use crate::models::enums::exit_reason::ExitReason;

/// A running agent: its event stream plus its controls.
pub struct AgentHandle {
    events: Receiver<AgentEvent>,
    control: Box<dyn AgentControl>,
}

impl AgentHandle {
    /// Builds a handle from a provider's channel and controls.
    pub fn new(events: Receiver<AgentEvent>, control: Box<dyn AgentControl>) -> Self {
        Self { events, control }
    }

    /// The stream of events, ending with `AgentEvent::Exited`.
    pub fn events(&self) -> &Receiver<AgentEvent> {
        &self.events
    }

    /// Hands the event stream to its single consumer; `events()` is then a closed channel.
    pub fn take_events(&mut self) -> Receiver<AgentEvent> {
        std::mem::replace(&mut self.events, mpsc::channel().1)
    }

    /// Splits the handle into its event stream and its shareable controls.
    pub fn split(self) -> (Receiver<AgentEvent>, Arc<dyn AgentControl>) {
        (self.events, Arc::from(self.control))
    }

    /// Asks the agent to stop.
    pub fn cancel(&self) -> Result<(), AgentError> {
        self.control.cancel()
    }

    /// Answers a pending permission request.
    pub fn reply_permission(&self, id: &str, allow: bool) -> Result<(), AgentError> {
        self.control.reply_permission(id, allow)
    }

    /// Sends a user message: `text` (empty for none) and `images`.
    pub fn send_message(&self, text: &str, images: &[AgentImage]) -> Result<(), AgentError> {
        self.control.send_message(text, images)
    }

    /// Sends the session's first user message.
    pub fn send_prompt(&self, text: &str) -> Result<(), AgentError> {
        self.control.send_prompt(text)
    }

    /// Interrupts the current turn, keeping the session alive.
    pub fn interrupt(&self) -> Result<(), AgentError> {
        self.control.interrupt()
    }

    /// Answers the pending question `id`.
    pub fn answer_question(&self, id: &str, answers: &[AgentAnswer]) -> Result<(), AgentError> {
        self.control.answer_question(id, answers)
    }

    /// Ends the agent's input.
    pub fn close_input(&self) -> Result<(), AgentError> {
        self.control.close_input()
    }

    /// Blocks until the agent ends.
    pub fn wait(&self) -> Result<ExitReason, AgentError> {
        self.control.wait()
    }
}

#[cfg(test)]
#[path = "../../tests/unit/agent_handle_tests.rs"]
mod tests;
