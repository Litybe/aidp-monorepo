use std::collections::BTreeMap;
use std::io::Write;
use std::path::PathBuf;
use std::sync::mpsc::Sender;
use std::sync::{Condvar, Mutex};
use std::time::Duration;

use aidp_agents::{
    models::{model_price::ModelPrice, token_usage::TokenUsage},
    AgentEvent,
};
use aidp_core::process_runner::SpawnedChild;

use super::hermes_acp_state::HermesAcpState;
use aidp_provider_stdio::ExitSignal;

/// One Hermes session over `hermes acp`: its single process and the state its threads share.
pub struct HermesAcpSession {
    pub(crate) spec: aidp_agents::models::agent_spec::AgentSpec,
    pub(crate) events: Sender<AgentEvent>,
    pub(crate) writer: Mutex<Option<Box<dyn Write + Send>>>,
    pub(crate) child: Mutex<Option<Box<dyn SpawnedChild>>>,
    pub(crate) state: Mutex<HermesAcpState>,
    pub(crate) changed: Condvar,
    pub(crate) exit: ExitSignal,
    /// Values of the provider environment, masked in everything the session reports.
    pub(crate) secrets: Vec<String>,
    /// The Hermes state database, the prices of the provider entry and the tokens already reported.
    pub(crate) state_db: Option<PathBuf>,
    pub(crate) prices: BTreeMap<String, ModelPrice>,
    pub(crate) billed: Mutex<TokenUsage>,
    /// What the session tree had cost when this process loaded it.
    pub(crate) loaded_cost: Mutex<f64>,
    pub(crate) startup_timeout: Duration,
    pub(crate) inactivity_timeout: Duration,
}
