use serde::{Deserialize, Serialize};

/// Utilization of one rate-limit window and the epoch second it resets at.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RateLimitWindow {
    pub utilization: f64,
    pub resets_at: i64,
}
