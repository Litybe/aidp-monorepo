use std::sync::Arc;
use std::time::Duration;

use aidp_agents::ProviderEntry;
use aidp_core::process_runner::ProcessRunner;

/// Runs the Antigravity CLI through an injected [`ProcessRunner`] under one configured provider id.
pub struct AntigravityProvider {
    pub(crate) runner: Arc<dyn ProcessRunner>,
    pub(crate) id: String,
    pub(crate) program: String,
    pub(crate) entry: ProviderEntry,
    pub(crate) startup_timeout: Duration,
    pub(crate) inactivity_timeout: Duration,
}
