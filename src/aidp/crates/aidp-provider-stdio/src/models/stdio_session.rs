use std::marker::PhantomData;
use std::sync::mpsc::Sender;
use std::sync::{Condvar, Mutex};

use aidp_agents::AgentEvent;
use aidp_core::process_runner::SpawnedChild;

use super::exit_signal::ExitSignal;
use super::session_setup::SessionSetup;
use super::turn_state::TurnState;

/// One session: the launch it repeats for each message and the state its processes share.
pub struct StdioSession<D> {
    pub(crate) setup: SessionSetup,
    pub(crate) events: Sender<AgentEvent>,
    pub(crate) state: Mutex<TurnState>,
    pub(crate) changed: Condvar,
    pub(crate) child: Mutex<Option<Box<dyn SpawnedChild>>>,
    pub(crate) exit: ExitSignal,
    pub(crate) dialect: PhantomData<fn() -> D>,
}
