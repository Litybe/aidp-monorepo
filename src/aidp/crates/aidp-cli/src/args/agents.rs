//! The `aidp agents` subcommand tree.

use crate::models::agent_args::ROUTE_KIND;
use crate::models::constants::agent_delegation::{
    DEFAULT_PERMISSION_MODE, DEFAULT_ROLE, DEFAULT_TIER, DEFAULT_TIMEOUT_SECS,
};
use aidp_agents::models::constants::permission_mode::PERMISSION_MODE_HELP;
use clap::Subcommand;
use std::path::PathBuf;

#[derive(Subcommand)]
pub enum AgentsOp {
    /// List the registered agents.
    List,
    /// Run one task on a provider and print the agent's final reply: how a session hands work
    /// to an agent of another provider. The task is `--prompt`, `--prompt-file`, else stdin.
    Run {
        /// Provider id of `~/.aidp/config.json`, or `auto` to let the routing matrix choose; it
        /// must have a runner.
        #[arg(long)]
        provider: String,
        /// Registered agent whose persona the task runs under.
        #[arg(long)]
        agent: Option<String>,
        /// Model tier or id, mapped through the provider's `models`.
        #[arg(long, default_value = DEFAULT_TIER)]
        model: String,
        #[arg(long, default_value = DEFAULT_PERMISSION_MODE, help = PERMISSION_MODE_HELP)]
        permission_mode: String,
        /// The task text.
        #[arg(long, conflicts_with = "prompt_file")]
        prompt: Option<String>,
        /// File holding the task text.
        #[arg(long)]
        prompt_file: Option<PathBuf>,
        /// Seconds after which the agent is stopped.
        #[arg(long, default_value_t = DEFAULT_TIMEOUT_SECS)]
        timeout_secs: u64,
    },
    /// Print, as JSON, the provider the routing matrix would choose for a launch: the matched
    /// rule, the chain, the availability of each provider. Nothing is started or recorded.
    Route {
        /// Agent role of the launch: analyzer, planner, executor, reviewer or a custom agent name.
        #[arg(long, default_value = DEFAULT_ROLE)]
        role: String,
        /// Model tier or id of the launch.
        #[arg(long, default_value = DEFAULT_TIER)]
        model: String,
        /// What launches the agent.
        #[arg(long, value_parser = ROUTE_KIND, default_value = "delegation")]
        kind: aidp_agents::RouteKind,
        /// Pipeline or template id of the launch.
        #[arg(long)]
        template: Option<String>,
        /// Stage name of the launch.
        #[arg(long)]
        stage: Option<String>,
        /// The prompt or task text, for the length and keyword conditions.
        #[arg(long, conflicts_with = "prompt_file")]
        prompt: Option<String>,
        /// File holding the prompt or task text.
        #[arg(long)]
        prompt_file: Option<PathBuf>,
    },
}
