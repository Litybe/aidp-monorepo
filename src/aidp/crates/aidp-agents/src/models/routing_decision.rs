use serde::{Deserialize, Serialize};

use super::provider_availability::ProviderAvailability;

/// The outcome of the matrix: the matched rule, its chain, each provider's availability and the pick.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoutingDecision {
    pub rule: String,
    pub chain: Vec<String>,
    pub availability: Vec<ProviderAvailability>,
    pub chosen: String,
    pub none_available: bool,
}

impl RoutingDecision {
    /// The providers of the chain that were unavailable, with their reasons.
    pub fn skipped(&self) -> Vec<&ProviderAvailability> {
        self.availability
            .iter()
            .filter(|entry| !entry.available)
            .collect()
    }
}
