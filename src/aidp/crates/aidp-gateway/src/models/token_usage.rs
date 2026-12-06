use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct TokenUsage {
    pub input: u64,
    pub output: u64,
    pub cache_read: u64,
    pub cache_create: u64,
}

impl TokenUsage {
    /// The same counters in the provider contract's type.
    pub fn to_agent(&self) -> aidp_agents::TokenUsage {
        aidp_agents::TokenUsage {
            input: self.input,
            output: self.output,
            cache_creation: self.cache_create,
            cache_read: self.cache_read,
        }
    }
}
