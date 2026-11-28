use std::io;
use std::process::Command;
use std::sync::Arc;

use aidp_agents::{AgentProvider, ProviderRunner};
use aidp_core::process_runner::ProcessSpec;

use super::provider_build::ProviderBuild;

/// Builds the provider of one configured id.
pub type ProviderFactory = Arc<dyn Fn(&ProviderBuild) -> Arc<dyn AgentProvider> + Send + Sync>;

/// Turns the process description of a launch into the command that runs it.
pub type CommandBuilder = Arc<dyn Fn(&ProcessSpec) -> io::Result<Command> + Send + Sync>;

/// What a runner contributes to the registry: how to build its providers and its commands.
#[derive(Clone)]
pub struct RunnerRegistration {
    pub runner: ProviderRunner,
    /// The id that launches this runner with no entry of its own, when it has one.
    pub default_id: Option<&'static str>,
    /// The program its providers ask the process runner for.
    pub program: &'static str,
    pub factory: ProviderFactory,
    pub command: CommandBuilder,
}
