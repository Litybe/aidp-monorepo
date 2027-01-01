use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use aidp_agents::models::agent_spec::AgentSpec;
use aidp_core::process_runner::ProcessRunner;

/// The launch a session repeats for each message.
pub struct SessionSetup {
    pub runner: Arc<dyn ProcessRunner>,
    pub program: PathBuf,
    pub fixed_args: Vec<String>,
    pub spec: AgentSpec,
    pub env: BTreeMap<String, String>,
    /// Values of the provider environment, masked in everything the session reports.
    pub secrets: Vec<String>,
    pub startup_timeout: Duration,
    pub inactivity_timeout: Duration,
}
