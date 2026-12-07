use std::io::Write;
use std::sync::mpsc::Sender;
use std::sync::{Condvar, Mutex};
use std::time::Duration;

use aidp_agents::AgentEvent;
use aidp_core::process_runner::SpawnedChild;

use super::exit_signal::ExitSignal;
use super::hermes_acp_state::HermesAcpState;

/// One Hermes session over `hermes acp`: its single process and the state its threads share.
pub struct HermesAcpSession {
    pub(crate) spec: aidp_agents::AgentSpec,
    pub(crate) events: Sender<AgentEvent>,
    pub(crate) writer: Mutex<Option<Box<dyn Write + Send>>>,
    pub(crate) child: Mutex<Option<Box<dyn SpawnedChild>>>,
    pub(crate) state: Mutex<HermesAcpState>,
    pub(crate) changed: Condvar,
    pub(crate) exit: ExitSignal,
    /// Values of the provider environment, masked in everything the session reports.
    pub(crate) secrets: Vec<String>,
    pub(crate) startup_timeout: Duration,
    pub(crate) inactivity_timeout: Duration,
}
