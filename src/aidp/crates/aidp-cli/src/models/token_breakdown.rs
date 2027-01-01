use aidp_core::models::run_state::StageUsage;
use aidp_core::tokens::TokenUsage;
use serde::Serialize;

/// The token counters of a stage, a model or an agent; field order is the written key order.
#[derive(Serialize)]
pub struct TokenBreakdown {
    pub cache_creation: u64,
    pub cache_read: u64,
    pub input: u64,
    pub output: u64,
}

impl From<&StageUsage> for TokenBreakdown {
    fn from(usage: &StageUsage) -> Self {
        Self {
            cache_creation: usage.cache_creation,
            cache_read: usage.cache_read,
            input: usage.input,
            output: usage.output,
        }
    }
}

impl From<&TokenUsage> for TokenBreakdown {
    fn from(usage: &TokenUsage) -> Self {
        Self {
            cache_creation: usage.cache_creation_input_tokens,
            cache_read: usage.cache_read_input_tokens,
            input: usage.input_tokens,
            output: usage.output_tokens,
        }
    }
}
