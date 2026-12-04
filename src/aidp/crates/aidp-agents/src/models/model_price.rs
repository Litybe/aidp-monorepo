use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::token_usage::TokenUsage;

const TOKENS_PER_UNIT: f64 = 1_000_000.0;

/// What one model costs, in USD per million tokens. A missing cache rate costs nothing.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ModelPrice {
    pub input: f64,
    pub output: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache_read: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache_write: Option<f64>,
}

// A price is a configured number, never NaN, so equality is total in practice.
impl Eq for ModelPrice {}

impl ModelPrice {
    /// The cost in USD of `usage` at this price.
    pub fn cost_of(&self, usage: &TokenUsage) -> f64 {
        let at = |tokens: u64, rate: f64| tokens as f64 * rate / TOKENS_PER_UNIT;
        at(usage.input, self.input)
            + at(usage.output, self.output)
            + at(usage.cache_read, self.cache_read.unwrap_or(0.0))
            + at(usage.cache_creation, self.cache_write.unwrap_or(0.0))
    }
}

/// The cost of `usage` on `model` at the configured `prices`; `None` when `model` is not priced there.
pub fn priced_by_entry(
    prices: &BTreeMap<String, ModelPrice>,
    model: Option<&str>,
    usage: &TokenUsage,
) -> Option<f64> {
    prices.get(model?).map(|price| price.cost_of(usage))
}

#[cfg(test)]
mod tests {
    use super::*;

    const USAGE: TokenUsage = TokenUsage {
        input: 1_000_000,
        output: 500_000,
        cache_creation: 0,
        cache_read: 2_000_000,
    };

    fn prices() -> BTreeMap<String, ModelPrice> {
        serde_json::from_str(r#"{"m":{"input":1.0,"output":2.0,"cache_read":0.5}}"#).unwrap()
    }

    #[test]
    fn prices_tokens_per_million_and_skips_a_missing_cache_rate() {
        assert_eq!(priced_by_entry(&prices(), Some("m"), &USAGE), Some(3.0));
    }

    #[test]
    fn an_unlisted_model_is_not_priced() {
        assert_eq!(priced_by_entry(&prices(), Some("other"), &USAGE), None);
        assert_eq!(priced_by_entry(&prices(), None, &USAGE), None);
    }
}
