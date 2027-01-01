//! What a Claude session costs: the CLI's own figure on Anthropic's endpoint, else the price grid.
//! An alias on its own endpoint is not billed by Anthropic: only its entry's `prices` count.

use aidp_agents::{
    models::{model_price::priced_by_entry, token_usage::TokenUsage},
    ProviderEntry,
};
use aidp_core::cost::PriceTable;
use aidp_core::models::constants::cost::UNKNOWN_TIER;

/// The cost of `usage` on `model` for a session of this provider; `endpoint_entry` is the entry
/// of an alias that overrides the Anthropic endpoint, `None` for a real Anthropic session.
pub fn session_cost(
    endpoint_entry: Option<&ProviderEntry>,
    model: Option<&str>,
    usage: &TokenUsage,
    reported: Option<f64>,
) -> Option<f64> {
    match endpoint_entry {
        Some(entry) => Some(priced_by_entry(entry, model, usage).unwrap_or(0.0)),
        None => reported.or_else(|| grid_cost(model?, usage)),
    }
}

/// The usage priced at the tier of `model` in the Anthropic grid (`AIDP_MODEL_PRICES` overrides it).
fn grid_cost(model: &str, usage: &TokenUsage) -> Option<f64> {
    let prices = PriceTable::from_env_or_embedded();
    let tier = prices.tier_key(model);
    if tier == UNKNOWN_TIER {
        return None;
    }
    let counted = aidp_core::tokens::TokenUsage {
        input_tokens: usage.input,
        output_tokens: usage.output,
        cache_creation_input_tokens: usage.cache_creation,
        cache_read_input_tokens: usage.cache_read,
        ..Default::default()
    };
    Some(prices.cost_usd(tier, &counted, None))
}

#[cfg(test)]
#[path = "../tests/unit/claude_cost_tests.rs"]
mod tests;
