use std::sync::Arc;

use aidp_agents::ProviderEntry;
use aidp_core::process_runner::ProcessRunner;

/// Everything a runner needs to build the provider of one configured id.
pub struct ProviderBuild {
    pub id: String,
    pub entry: ProviderEntry,
    pub runner: Arc<dyn ProcessRunner>,
}
