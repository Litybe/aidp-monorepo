use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use aidp_agents::AgentEvent;
use aidp_core::process_runner::{ProcessRunner, SpawnedChild};

use super::antigravity_turn_state::AntigravityTurnState;
use super::exit_signal::ExitSignal;

/// One Antigravity session: the launch it repeats for each message and the state its processes share.
pub struct AntigravitySession {
    pub(crate) runner: Arc<dyn ProcessRunner>,
    pub(crate) program: PathBuf,
    pub(crate) fixed_args: Vec<String>,
    pub(crate) spec: aidp_agents::AgentSpec,
    pub(crate) env: BTreeMap<String, String>,
    pub(crate) events: Sender<AgentEvent>,
    pub(crate) state: Mutex<AntigravityTurnState>,
    pub(crate) changed: Condvar,
    pub(crate) child: Mutex<Option<Box<dyn SpawnedChild>>>,
    pub(crate) exit: ExitSignal,
    /// Values of the provider environment, masked in everything the session reports.
    pub(crate) secrets: Vec<String>,
    pub(crate) startup_timeout: Duration,
    pub(crate) inactivity_timeout: Duration,
}
