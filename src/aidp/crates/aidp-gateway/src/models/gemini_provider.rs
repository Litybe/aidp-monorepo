use std::sync::Arc;

use aidp_agents::UnenforcedRules;
use aidp_core::process_runner::ProcessRunner;

/// Runs the Gemini CLI through an injected [`ProcessRunner`] under one configured provider id.
pub struct GeminiProvider {
    pub(crate) runner: Arc<dyn ProcessRunner>,
    pub(crate) id: String,
    pub(crate) program: String,
    pub(crate) fixed_args: Vec<String>,
    pub(crate) unenforced_rules: UnenforcedRules,
}
