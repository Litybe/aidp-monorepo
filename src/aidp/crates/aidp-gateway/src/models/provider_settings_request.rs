use serde::Deserialize;

use super::provider_input::ProviderInput;
use super::routing_input::RoutingInput;

/// The body of `PUT /api/settings/providers`: the whole `providers` and `routing` keys.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct ProviderSettingsRequest {
    pub default: Option<String>,
    pub providers: Vec<ProviderInput>,
    pub routing: RoutingInput,
}
