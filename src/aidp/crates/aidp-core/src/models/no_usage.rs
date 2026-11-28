use crate::tokens::{AgentUsage, TokenUsage};
use crate::usage_reader::UsageReader;
use std::path::Path;

/// A usage reader with no transcripts: every stage falls back to its budget counters.
pub struct NoUsage;

impl UsageReader for NoUsage {
    fn run_agents(&self, _: &Path, _: &str, _: Option<&str>) -> Option<Vec<AgentUsage>> {
        None
    }

    fn agent_tokens(&self, _: &str, _: &str) -> anyhow::Result<TokenUsage> {
        anyhow::bail!("no transcripts are available")
    }
}
