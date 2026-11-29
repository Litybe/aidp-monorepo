//! The port through which a run's per-agent token usage is read from the agent provider's transcripts.

use crate::tokens::{AgentUsage, TokenUsage};
use std::path::Path;

pub use crate::models::no_usage::NoUsage;

/// Reads the usage of the agents a run launched; the provider owns where and how its transcripts are kept.
pub trait UsageReader: Send + Sync {
    /// The agents attributed to `run_id` in `workspace_root` whose transcripts were written since
    /// `run_started_at` (RFC 3339), or `None` when no transcripts are available.
    fn run_agents(
        &self,
        workspace_root: &Path,
        run_id: &str,
        run_started_at: Option<&str>,
    ) -> Option<Vec<AgentUsage>>;

    /// The token usage of agent `agent_id` of session `session_id`.
    fn agent_tokens(&self, session_id: &str, agent_id: &str) -> anyhow::Result<TokenUsage>;
}
