use super::usage_block::UsageBlock;
use crate::models::constants::claude_usage::UNIDENTIFIED_MESSAGE_PREFIX;
use aidp_core::tokens::TokenUsage;
use std::collections::BTreeMap;

/// Sums a transcript's usage, the last line of each `message.id` winning: streaming replays an id
/// with growing output while input and cache stay frozen.
#[derive(Default)]
pub struct UsageAccumulator {
    by_id: BTreeMap<String, UsageBlock>,
}

impl UsageAccumulator {
    /// Records the usage of line `index`; a message without an id counts on its own.
    pub fn insert(&mut self, index: usize, id: Option<String>, usage: UsageBlock) {
        let key = id.unwrap_or_else(|| format!("{UNIDENTIFIED_MESSAGE_PREFIX}{index}"));
        self.by_id.insert(key, usage);
    }

    pub fn total(&self) -> TokenUsage {
        let mut usage = TokenUsage::default();
        for block in self.by_id.values() {
            usage.input_tokens += block.input_tokens;
            usage.output_tokens += block.output_tokens;
            usage.cache_creation_input_tokens += block.cache_creation_input_tokens;
            usage.cache_read_input_tokens += block.cache_read_input_tokens;
            if let Some(creation) = &block.cache_creation {
                usage.cache_creation_5m_tokens += creation.ephemeral_5m_input_tokens;
                usage.cache_creation_1h_tokens += creation.ephemeral_1h_input_tokens;
            }
        }
        usage.total_tokens = usage.input_tokens + usage.output_tokens;
        usage.billable_total = usage.input_tokens
            + usage.output_tokens
            + usage.cache_creation_input_tokens
            + usage.cache_read_input_tokens;
        usage
    }
}
