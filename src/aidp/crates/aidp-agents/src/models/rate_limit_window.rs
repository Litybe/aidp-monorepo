use aidp_api_types::UsageLevel;
use serde::ser::SerializeStruct;
use serde::{Deserialize, Serialize, Serializer};

/// Utilization of one rate-limit window and the epoch second it resets at.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RateLimitWindow {
    pub utilization: f64,
    pub resets_at: i64,
}

impl RateLimitWindow {
    /// At or over `limit` in a window not yet reset at `now_s`; a reset of 0 is unknown and still counts.
    pub fn is_saturated(&self, limit: f64, now_s: i64) -> bool {
        self.utilization >= limit && (self.resets_at <= 0 || self.resets_at > now_s)
    }
}

/// Adds `level`, derived from `utilization`, so snapshots stored before it existed carry it too.
impl Serialize for RateLimitWindow {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut window = serializer.serialize_struct("RateLimitWindow", 3)?;
        window.serialize_field("utilization", &self.utilization)?;
        window.serialize_field("resetsAt", &self.resets_at)?;
        window.serialize_field("level", &UsageLevel::of_used(self.utilization))?;
        window.end()
    }
}

#[cfg(test)]
#[path = "../../tests/unit/rate_limit_window_tests.rs"]
mod tests;
