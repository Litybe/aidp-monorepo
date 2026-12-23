use serde::Serialize;

use super::provider_view::ProviderView;
use super::routing_view::RoutingView;

/// The body of `GET /api/settings/providers`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(rename = "ProviderSettings"))]
#[serde(rename_all = "camelCase")]
pub struct ProviderSettingsView {
    pub default: Option<String>,
    pub tiers: Vec<String>,
    pub runners: Vec<String>,
    pub providers: Vec<ProviderView>,
    pub routing: RoutingView,
    pub secrets_writable: bool,
}
