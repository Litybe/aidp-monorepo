use std::sync::{Arc, Mutex};

use aidp_agents::config::FAKE_PROVIDER;
use aidp_agents::models::agent_spec::AgentSpec;

use crate::models::fake_script::FakeScript;

/// Scripted agent provider that runs no LLM and records launched specs.
pub struct FakeProvider {
    pub(crate) id: String,
    pub(crate) script: FakeScript,
    pub(crate) launched: Arc<Mutex<Vec<AgentSpec>>>,
    pub(crate) messages: Arc<Mutex<Vec<String>>>,
    pub(crate) resume: bool,
}

impl FakeProvider {
    /// Builds a provider that plays `script` on every start.
    pub fn new(script: FakeScript) -> Self {
        Self {
            id: FAKE_PROVIDER.to_string(),
            script,
            launched: Arc::new(Mutex::new(Vec::new())),
            messages: Arc::new(Mutex::new(Vec::new())),
            resume: true,
        }
    }

    /// Makes the provider report `id` instead of `fake`.
    pub fn with_id(mut self, id: &str) -> Self {
        self.id = id.to_string();
        self
    }

    /// Makes the provider report that it cannot resume a session.
    pub fn without_resume(mut self) -> Self {
        self.resume = false;
        self
    }

    /// Messages sent to the agents it started, in order.
    pub fn messages(&self) -> Vec<String> {
        self.messages.lock().expect("messages lock").clone()
    }

    /// Specs received by `start`, in order.
    pub fn launched(&self) -> Vec<AgentSpec> {
        self.launched.lock().expect("launched lock").clone()
    }
}
