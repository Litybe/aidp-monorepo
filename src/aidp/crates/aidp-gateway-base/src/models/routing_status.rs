use serde::Serialize;

/// One provider as routing sees it now: its subscription, its cooldown and what keeps it out of a chain.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoutingStatus {
    pub provider: String,
    pub on_subscription: bool,
    pub cooldown_until_ms: Option<i64>,
    pub unavailable: Option<String>,
}
