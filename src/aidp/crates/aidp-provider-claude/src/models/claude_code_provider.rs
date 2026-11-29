use std::sync::Arc;

use aidp_agents::ProviderEntry;
use aidp_core::process_runner::ProcessRunner;

/// Runs the `claude` CLI through an injected [`ProcessRunner`]; `program` and `args` come from the providers config.
/// An alias carries its own id and its entry's environment; the built-in `claude` carries none.
pub struct ClaudeCodeProvider {
    pub(crate) runner: Arc<dyn ProcessRunner>,
    pub(crate) id: String,
    pub(crate) program: String,
    pub(crate) args: Vec<String>,
    pub(crate) alias: Option<ProviderEntry>,
}
