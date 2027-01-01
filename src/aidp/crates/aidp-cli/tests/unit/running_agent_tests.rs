use std::sync::atomic::{AtomicUsize, Ordering};

use aidp_agents::{models::enums::agent_error::AgentError, ExitReason};

use super::*;

const INTERRUPT_EXIT: i32 = 130;

#[derive(Default)]
struct CountingControl {
    cancels: AtomicUsize,
}

impl AgentControl for CountingControl {
    fn cancel(&self) -> Result<(), AgentError> {
        self.cancels.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }

    fn reply_permission(&self, _id: &str, _allow: bool) -> Result<(), AgentError> {
        Err(AgentError::UnsupportedControl)
    }

    fn wait(&self) -> Result<ExitReason, AgentError> {
        Ok(ExitReason::Cancelled)
    }
}

#[test]
fn an_interrupt_stops_the_agent_and_exits_130() {
    let control = Arc::new(CountingControl::default());
    let _guard = RunningAgent::new(control.clone());

    assert_eq!(interrupt(), INTERRUPT_EXIT);
    assert_eq!(control.cancels.load(Ordering::SeqCst), 1);
}
