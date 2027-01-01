use std::sync::Arc;
use std::time::Duration;

use aidp_agents::ProviderEntry;
use aidp_core::process_runner::ProcessRunner;

/// Runs one CLI through an injected [`ProcessRunner`] under one configured provider id.
pub struct CliProvider<D> {
    pub runner: Arc<dyn ProcessRunner>,
    pub id: String,
    pub program: String,
    pub entry: ProviderEntry,
    pub startup_timeout: Duration,
    pub inactivity_timeout: Duration,
    /// What this CLI holds beyond the shared launch.
    pub cli: D,
}
