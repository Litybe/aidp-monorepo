use std::sync::Arc;

use aidp_core::process_runner::ProcessRunner;

/// Runs the `claude` CLI through an injected [`ProcessRunner`]; `program` and `args` come from the providers config.
pub struct ClaudeCodeProvider {
    pub(crate) runner: Arc<dyn ProcessRunner>,
    pub(crate) program: String,
    pub(crate) args: Vec<String>,
}
