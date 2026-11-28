use std::sync::mpsc::{self, Receiver};

use crate::handle::AgentControl;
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
}

#[cfg(test)]
#[path = "../../tests/unit/agent_handle_tests.rs"]
mod tests;
