use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use aidp_agents::ProviderEntry;
use aidp_core::process_runner::ProcessRunner;

/// Runs the Gemini CLI through an injected [`ProcessRunner`] under one configured provider id.
pub struct GeminiProvider {
    pub(crate) runner: Arc<dyn ProcessRunner>,
    pub(crate) id: String,
    pub(crate) program: String,
    pub(crate) entry: ProviderEntry,
    pub(crate) startup_timeout: Duration,
    pub(crate) inactivity_timeout: Duration,
    /// The models gemini --list-models printed, once its single background run is done.
    pub(crate) listed_models: Arc<Mutex<Vec<String>>>,
    /// True once that run was started.
    pub(crate) listing_started: Arc<AtomicBool>,
}
