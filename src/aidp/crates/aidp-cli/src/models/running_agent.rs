use std::sync::{Arc, Mutex, Once};

use aidp_agents::AgentControl;
use aidp_core::sync::lock;

use super::constants::agent_delegation::INTERRUPTED_EXIT_CODE;

static ACTIVE: Mutex<Option<Arc<dyn AgentControl>>> = Mutex::new(None);
static HANDLER: Once = Once::new();

/// A delegated agent that is cancelled when this guard is dropped (an early return, a panic) or
/// when the process gets Ctrl-C or SIGTERM, which exits with the conventional interrupt code.
pub struct RunningAgent {
    control: Arc<dyn AgentControl>,
}

impl RunningAgent {
    /// Guards `control` and routes the process interrupt signals to it.
    pub fn new(control: Arc<dyn AgentControl>) -> Self {
        *lock(&ACTIVE) = Some(control.clone());
        HANDLER.call_once(|| {
            let _ = ctrlc::set_handler(|| {
                if let Some(control) = lock(&ACTIVE).take() {
                    let _ = control.cancel();
                }
                std::process::exit(INTERRUPTED_EXIT_CODE);
            });
        });
        Self { control }
    }
}

impl Drop for RunningAgent {
    fn drop(&mut self) {
        lock(&ACTIVE).take();
        let _ = self.control.cancel();
    }
}
