//! Serde mirrors of `src/aidp-studio/src/api/types*`. Every struct is `#[serde(default)]`: a missing
//! field takes its default, an unknown one is ignored. Statuses stay `String` (the daemon may add some).
mod flows;
pub mod issue;
mod runs;
mod tickets;
mod unity;

pub use flows::*;
pub use runs::*;
pub use tickets::*;
pub use unity::*;

use serde::{Deserialize, Deserializer};
use serde_json::Value;

/// A list answer that comes bare (`[..]`) or wrapped (`{"items": [..]}`).
#[derive(Debug, Clone)]
pub struct List<T>(pub Vec<T>);

impl<T> Default for List<T> {
    fn default() -> Self {
        List(Vec::new())
    }
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for List<T> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Shape<T> {
            Bare(Vec<T>),
            Wrapped { items: Vec<T> },
        }
        Ok(List(match Shape::deserialize(d)? {
            Shape::Bare(v) | Shape::Wrapped { items: v } => v,
        }))
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RateLimitWindow {
    /// Fraction used, 0..1.
    pub utilization: f64,
    /// UNIX seconds.
    pub resets_at: f64,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RateLimitSnapshot {
    pub status: String,
    pub is_using_overage: bool,
    pub five_hour: Option<RateLimitWindow>,
    pub seven_day: Option<RateLimitWindow>,
    /// UNIX milliseconds.
    pub observed_at: f64,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SessionCounts {
    pub running: u32,
    pub queued: u32,
    pub total: u32,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AutomationCounts {
    pub enabled: u32,
    pub total: u32,
}

/// `GET /api/gateway/status`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct GatewayStatus {
    pub uptime_sec: f64,
    pub started_at: String,
    pub sessions: SessionCounts,
    pub automations: AutomationCounts,
    pub hooks_enabled: bool,
    pub skill_root: Option<String>,
    pub aidp_bin: Option<String>,
    pub vault: Option<String>,
    pub state_dir: String,
    pub rate_limit: Option<RateLimitSnapshot>,
    pub capabilities: std::collections::HashMap<String, bool>,
}

/// The persisted verdict of the last dispatcher tick: `allow` | `conservative` | `wait` | `paused` | "".
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct BudgetVerdict {
    pub verdict: String,
    pub max_launches: u32,
    pub why: String,
    pub utilization5h: f64,
    pub utilization7d: f64,
    pub limit5h: f64,
    pub limit7d: f64,
    pub reserve5h: f64,
    pub reserve7d: f64,
    pub unreflected: f64,
    pub resets_at5h: Option<String>,
    pub wait_window: Option<String>,
    pub observed_at: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct LiveWindow {
    pub utilization: f64,
    pub resets_at: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct LiveRateLimit {
    pub status: String,
    pub is_using_overage: bool,
    pub five_hour: Option<LiveWindow>,
    pub seven_day: Option<LiveWindow>,
    pub observed_at: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Reserves {
    pub five_hour: f64,
    pub seven_day: f64,
    pub learned: bool,
}

/// `GET /api/dispatcher/budget`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DispatcherBudget {
    pub verdict: BudgetVerdict,
    pub live: Option<LiveRateLimit>,
    pub reserves: Reserves,
    pub unreflected: f64,
    pub stats: Value,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DispatcherSlots {
    pub used: u32,
    pub max: u32,
    pub test_used: u32,
    pub test_max: u32,
    pub bug_used: Option<u32>,
    pub bug_max: Option<u32>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DispatcherRunning {
    pub key: String,
    pub session_id: String,
    pub project: String,
    pub started_at: String,
}

/// `GET /api/dispatcher`: `mode` is `normal` | `waiting` | `paused`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DispatcherState {
    pub mode: String,
    pub paused: bool,
    pub wait_until: Option<String>,
    pub last_tick_at: String,
    pub last_reason: String,
    pub slots: DispatcherSlots,
    pub running: Vec<DispatcherRunning>,
}

/// One item of `GET /api/inbox`, most urgent first. `kind`: gate | pr.attention | failure |
/// skippedAutomation | runningSession | flow.human. `action`: reply | launch | open | dismiss | decide.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct InboxEntry {
    pub kind: String,
    pub action: String,
    pub title: String,
    pub detail: Option<String>,
    pub session_id: Option<String>,
    pub fingerprint: Option<String>,
    pub automation_id: Option<String>,
    pub project_id: Option<String>,
    pub project_name: Option<String>,
    pub at: String,
    pub urgency: f64,
}

/// One registered repository of `GET /api/projects`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Project {
    pub id: String,
    pub name: String,
    pub path: String,
    pub runs_count: u32,
}

/// One frame of `GET /api/events`; `id` grows by one per event, `ts` is UNIX ms.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct BusEvent {
    pub id: u64,
    #[serde(rename = "type")]
    pub kind: String,
    pub ts: f64,
    pub data: Value,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_and_unknown_fields() {
        let s: GatewayStatus =
            serde_json::from_str(r#"{"uptimeSec":3.5,"nope":1,"sessions":{"running":2}}"#).unwrap();
        assert_eq!(s.sessions.running, 2);
        assert_eq!(s.sessions.total, 0);
        assert!(s.rate_limit.is_none());
    }

    #[test]
    fn list_shapes() {
        let a: List<Project> = serde_json::from_str(r#"[{"id":"p"}]"#).unwrap();
        let b: List<Project> =
            serde_json::from_str(r#"{"items":[{"id":"q","runsCount":4}]}"#).unwrap();
        assert_eq!((a.0[0].id.as_str(), b.0[0].runs_count), ("p", 4));
    }

    #[test]
    fn snake_case_flow() {
        let f: FlowRun = serde_json::from_str(
            r#"{"key":"K","started_at":"x","steps":{"a":{"status":"done","started_at":"y"}}}"#,
        )
        .unwrap();
        assert_eq!(f.steps["a"].started_at.as_deref(), Some("y"));
    }
}
