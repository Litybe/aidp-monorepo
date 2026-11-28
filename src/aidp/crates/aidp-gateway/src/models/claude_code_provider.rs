use std::sync::Arc;

use aidp_core::process_runner::ProcessRunner;

/// Runs the `claude` CLI through an injected [`ProcessRunner`], under the id it was built for.
pub struct ClaudeCodeProvider {
    pub(crate) runner: Arc<dyn ProcessRunner>,
    pub(crate) id: String,
    pub(crate) on_subscription: bool,
}
