use super::Price;
use crate::models::enums::ModelTier;
use crate::models::run_state::StageUsage;
use aidp_agents::models::token_usage::per_million;

/// A named all-one-model baseline for counterfactual repricing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CounterfactualBaseline {
    AllOpus,
    AllSonnet,
    AllHaiku,
}

impl CounterfactualBaseline {
    /// Model the baseline reprices every stage at.
    pub const fn model(self) -> &'static str {
        match self {
            Self::AllOpus => ModelTier::claude_alias(ModelTier::High),
            Self::AllSonnet => ModelTier::claude_alias(ModelTier::Medium),
            Self::AllHaiku => ModelTier::claude_alias(ModelTier::Low),
        }
    }

    /// Display label: the prefix followed by the model name.
    pub fn label(self) -> String {
        format!("{BASELINE_LABEL_PREFIX}{}", self.model())
    }
}

pub const BASELINE_LABEL_PREFIX: &str = "all-";
pub const ALL_BASELINES_SELECTOR: &str = "all";

pub const COUNTERFACTUAL_BASELINES: &[CounterfactualBaseline] = &[
    CounterfactualBaseline::AllOpus,
    CounterfactualBaseline::AllSonnet,
    CounterfactualBaseline::AllHaiku,
];

/// Cost in USD of the four token counters at `price`, cache writes at the 5m rate.
pub fn reprice_counters(
    input: u64,
    output: u64,
    cache_creation: u64,
    cache_read: u64,
    price: &Price,
) -> f64 {
    per_million(input, price.input)
        + per_million(output, price.output)
        + per_million(cache_creation, price.cache_write_5m)
        + per_million(cache_read, price.cache_read)
}

/// Cost in USD of one model's usage at `price`.
pub fn reprice_usage(usage: &StageUsage, price: &Price) -> f64 {
    reprice_counters(
        usage.input,
        usage.output,
        usage.cache_creation,
        usage.cache_read,
        price,
    )
}

#[cfg(test)]
#[path = "../../tests/unit/cost_repricing_tests.rs"]
mod tests;
