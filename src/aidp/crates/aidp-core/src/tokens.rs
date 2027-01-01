//! Neutral token and per-agent usage records; the provider reads them from its transcripts.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TokenUsage {
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cache_creation_input_tokens: u64,
    pub cache_read_input_tokens: u64,
    /// `input_tokens + output_tokens` ONLY. This is the public output of
    /// `aidp run stage-tokens` — do not change its meaning, a downstream
    /// consumer depends on it. The full billable total is `billable_total`.
    pub total_tokens: u64,
    /// input + output + cache_creation + cache_read. Additive field, does
    /// not replace `total_tokens`.
    #[serde(default)]
    pub billable_total: u64,
    /// Ephemeral 5-minute cache-write volume (part of
    /// `cache_creation_input_tokens`, priced separately — see `cost.rs`).
    #[serde(default)]
    pub cache_creation_5m_tokens: u64,
    /// Ephemeral 1-hour cache-write volume (part of
    /// `cache_creation_input_tokens`, priced separately — see `cost.rs`).
    #[serde(default)]
    pub cache_creation_1h_tokens: u64,
}

impl TokenUsage {
    /// The four counters every provider reports.
    pub fn counts(&self) -> aidp_agents::models::token_usage::TokenUsage {
        aidp_agents::models::token_usage::TokenUsage {
            input: self.input_tokens,
            output: self.output_tokens,
            cache_creation: self.cache_creation_input_tokens,
            cache_read: self.cache_read_input_tokens,
        }
    }
}

/// Per-agent usage, attributed to a run/stage/task by scanning the JSONL
/// prompt text (line 0's `message.content`), so it works for any pipeline
/// version whose `prompt.rs`/`workflow_emit.rs` follow the same headers.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AgentUsage {
    pub agent_id: String,
    pub wf_run_id: Option<String>,
    pub session_id: Option<String>,
    pub stage: Option<String>,
    pub task_id: Option<String>,
    pub model: Option<String>,
    pub agent_type: Option<String>,
    pub usage: TokenUsage,
    pub messages: u32,
    pub first_ts: Option<String>,
    pub last_ts: Option<String>,
}
