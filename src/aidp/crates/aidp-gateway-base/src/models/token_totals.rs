use serde::{Deserialize, Serialize};

/// Token counters of a session, a stage or a ticket.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct TokenTotals {
    pub input: u64,
    pub output: u64,
    pub cache_read: u64,
    pub cache_create: u64,
}

impl From<aidp_agents::models::token_usage::TokenUsage> for TokenTotals {
    fn from(usage: aidp_agents::models::token_usage::TokenUsage) -> Self {
        Self {
            input: usage.input,
            output: usage.output,
            cache_read: usage.cache_read,
            cache_create: usage.cache_creation,
        }
    }
}

impl TokenTotals {
    /// Every counter added up.
    pub fn total(&self) -> u64 {
        self.to_agent().total()
    }

    /// Cache reads and cache writes together.
    pub fn cache(&self) -> u64 {
        self.cache_read + self.cache_create
    }

    pub fn add(&mut self, other: &TokenTotals) {
        let mut counts = self.to_agent();
        counts.add(&other.to_agent());
        *self = counts.into();
    }

    /// The same counters in the provider contract's type.
    pub fn to_agent(&self) -> aidp_agents::models::token_usage::TokenUsage {
        aidp_agents::models::token_usage::TokenUsage {
            input: self.input,
            output: self.output,
            cache_creation: self.cache_create,
            cache_read: self.cache_read,
        }
    }
}
