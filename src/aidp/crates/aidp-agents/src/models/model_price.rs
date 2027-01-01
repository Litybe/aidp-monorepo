use serde::{Deserialize, Serialize};

use super::provider_entry::ProviderEntry;
use super::token_usage::TokenUsage;
use crate::tier::{canonical_models, canonical_tier};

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

/// The cost of `usage` on `model` at the entry's `prices`; `None` when it is not priced there.
/// A session records the tier it asked for, so `model` is an exact key of `prices` or a tier of
/// the entry's `models` (legacy Claude names included) whose mapped model is.
pub fn priced_by_entry(
    entry: &ProviderEntry,
    model: Option<&str>,
    usage: &TokenUsage,
) -> Option<f64> {
    let model = model?;
    let tiers = canonical_models(&entry.models);
    let mapped = tiers.get(&canonical_tier(model)).map(String::as_str);
    let price = entry
        .prices
        .get(model)
        .or_else(|| entry.prices.get(mapped?));
    price.map(|price| price.cost_of(usage))
}

#[cfg(test)]
#[path = "../../tests/unit/model_price_tests.rs"]
mod tests;
