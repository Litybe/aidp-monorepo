//! The runner registry: which provider an id launches on, built from its config entry.

use std::collections::BTreeMap;
use std::sync::Arc;

use aidp_agents::{AgentProvider, ProviderEntry, ProviderRunner, ProvidersConfig};
use aidp_core::process_runner::{OsProcessRunner, ProcessRunner};

use crate::claude_provider::ClaudeCodeProvider;
use crate::gemini_provider::GeminiProvider;
pub use crate::models::runner_registration::{CommandBuilder, ProviderFactory};
pub use crate::models::{ProviderBuild, RunnerRegistration, RunnerRegistry};

impl RunnerRegistry {
    /// A registry with no runner.
    pub fn empty() -> Self {
        Self::default()
    }

    /// The runners the gateway ships: add a runner with one `register` line here.
    pub fn builtin() -> Self {
        Self::empty()
            .register(ClaudeCodeProvider::registration())
            .register(GeminiProvider::registration())
    }

    /// Adds a runner, replacing the registration it already has.
    pub fn register(mut self, registration: RunnerRegistration) -> Self {
        self.registrations
            .retain(|known| known.runner != registration.runner);
        self.registrations.push(registration);
        self
    }

    fn registration(&self, runner: ProviderRunner) -> Option<&RunnerRegistration> {
        self.registrations
            .iter()
            .find(|registration| registration.runner == runner)
    }

    /// The runners a config entry can declare, in registration order.
    pub fn runners(&self) -> Vec<ProviderRunner> {
        self.registrations
            .iter()
            .map(|registration| registration.runner)
            .collect()
    }

    /// The ids that launch with no config entry, one per runner that has such an id.
    pub fn default_ids(&self) -> Vec<&'static str> {
        self.registrations
            .iter()
            .filter_map(|registration| registration.default_id)
            .collect()
    }

    /// The id a launch uses when nothing selects a provider.
    pub fn default_id(&self) -> Option<&'static str> {
        self.default_ids().into_iter().next()
    }

    /// True for an id that launches without an entry.
    pub fn is_builtin(&self, id: &str) -> bool {
        self.default_ids().contains(&id)
    }

    /// The runner an entry-less id is fixed to, `None` for any other id.
    pub fn fixed_runner(&self, id: &str) -> Option<ProviderRunner> {
        self.registrations
            .iter()
            .find(|registration| registration.default_id == Some(id))
            .map(|registration| registration.runner)
    }

    /// The runner of an id: its entry's, else the one its built-in id is fixed to.
    pub fn runner_of(&self, id: &str, config: &ProvidersConfig) -> Option<ProviderRunner> {
        config
            .entries
            .get(id)
            .and_then(|entry| entry.runner)
            .or_else(|| self.fixed_runner(id))
    }

    /// The provider `id` launches on, built from its entry; `None` when its runner is unknown.
    pub fn build(
        &self,
        id: &str,
        config: &ProvidersConfig,
        runner: &Arc<dyn ProcessRunner>,
    ) -> Option<Arc<dyn AgentProvider>> {
        let registration = self.registration(self.runner_of(id, config)?)?;
        let build = ProviderBuild {
            id: id.to_string(),
            entry: config.entries.get(id).cloned().unwrap_or_default(),
            runner: runner.clone(),
        };
        Some((registration.factory)(&build))
    }

    /// A provider built only to be asked about itself, never started.
    pub fn describe(&self, id: &str, config: &ProvidersConfig) -> Option<Arc<dyn AgentProvider>> {
        let inert: Arc<dyn ProcessRunner> = Arc::new(OsProcessRunner);
        self.build(id, config, &inert)
    }

    /// The providers of the ids that launch without an entry.
    pub fn default_providers(
        &self,
        runner: &Arc<dyn ProcessRunner>,
    ) -> Vec<Arc<dyn AgentProvider>> {
        self.registrations
            .iter()
            .filter_map(|registration| {
                let id = registration.default_id?;
                let build = ProviderBuild {
                    id: id.to_string(),
                    entry: ProviderEntry::default(),
                    runner: runner.clone(),
                };
                Some((registration.factory)(&build))
            })
            .collect()
    }

    /// The command builder of each program a registered runner asks the process runner for.
    pub fn command_builders(&self) -> BTreeMap<String, CommandBuilder> {
        self.registrations
            .iter()
            .map(|registration| {
                (
                    registration.program.to_string(),
                    registration.command.clone(),
                )
            })
            .collect()
    }
}

#[cfg(test)]
#[path = "../tests/unit/provider_registry_tests.rs"]
mod tests;
