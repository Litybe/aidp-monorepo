use aidp_api_types::UsageLevel;
use serde::Serialize;

/// One rate-limit window as the budget explainer shows it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveWindow {
    pub utilization: f64,
    pub resets_at: Option<String>,
    pub level: UsageLevel,
}
