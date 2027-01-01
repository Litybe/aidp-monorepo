//! The shape of `dispatcher.json` (in the state directory): what `aidp-gateway`'s dispatcher
//! writes on every tick. The gateway imports it instead of redeclaring it.

use crate::budget::WindowKind;
use crate::models::enums::dispatcher_mode::DispatcherMode;
use crate::models::enums::verdict_kind::VerdictKind;
use serde::{Deserialize, Deserializer, Serialize};

/// The exact shape of `dispatcher.json`, documented in `docs/gateway-api.md`; its own key set
/// never varies (`dispatcher_state_shape_is_stable` in `aidp-gateway`).
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DispatcherState {
    /// `None`, written as an empty string, before a first tick or for an unknown label.
    #[serde(with = "mode_text")]
    pub mode: Option<DispatcherMode>,
    pub paused: bool,
    /// RFC3339 instant the budget guard waits for, or `null` when it is not waiting.
    pub wait_until: Option<String>,
    pub last_tick_at: String,
    pub last_reason: String,
    pub slots: SlotsState,
    pub running: Vec<RunningEntry>,
    pub last_plan: LastPlan,
    /// Budget verdict of the last tick. Defaulted, so a file without the key still loads
    /// instead of resetting the state and forgetting an in-flight wait.
    #[serde(default)]
    pub budget: BudgetState,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SlotsState {
    pub used: usize,
    pub max: usize,
    /// Test lane: test flows running (all projects) and the per-project ceiling.
    #[serde(default)]
    pub test_used: usize,
    #[serde(default)]
    pub test_max: usize,
    /// Bug lane: bug tickets running and the ceiling.
    #[serde(default)]
    pub bug_used: usize,
    #[serde(default)]
    pub bug_max: usize,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RunningEntry {
    pub key: String,
    pub session_id: String,
    pub project: String,
    pub started_at: String,
    /// Non-fatal notes recorded when the session was started.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<String>,
}

/// The warning recorded when a start is refused by the worktree cap, e.g.
/// `worktree-cap: 3 already open (A, B, C)`.
pub fn worktree_cap_warning(max: usize, holders: &[String]) -> String {
    format!(
        "{}: {max} already open ({})",
        crate::plan::SKIP_WORKTREE_CAP,
        holders.join(", ")
    )
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LastPlan {
    pub launched: Vec<String>,
    pub skipped: Vec<SkippedEntry>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SkippedEntry {
    pub key: String,
    pub reason: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

/// Budget verdict and latest utilization windows of one provider in the routing chain.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ProviderBudgetState {
    pub provider: String,
    pub verdict: String,
    pub available: bool,
    pub max_launches: usize,
    pub why: String,
    pub utilization_5h: Option<f64>,
    pub utilization_7d: Option<f64>,
    pub utilization_monthly: Option<f64>,
    pub resets_at_5h: Option<String>,
    pub resets_at_7d: Option<String>,
    pub wait_until: Option<String>,
}

/// Flat budget verdict shared by the dispatcher and `GET /api/dispatcher`; the conversion lives
/// in `aidp-gateway`. Keys are pinned by `budget_state_key_set_is_stable`.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BudgetState {
    /// `None`, written as an empty string, before a first budget-aware tick or for an unknown
    /// label.
    #[serde(with = "verdict_text")]
    pub verdict: Option<VerdictKind>,
    pub max_launches: usize,
    /// Human-readable explanation, e.g. `"fenêtre 5 h à 87 % ≥ 80 %"`. Empty when there is nothing to say.
    pub why: String,
    pub utilization_5h: f64,
    pub utilization_7d: f64,
    pub limit_5h: f64,
    pub limit_7d: f64,
    pub reserve_5h: f64,
    pub reserve_7d: f64,
    pub unreflected: usize,
    /// RFC3339, or `null` when no 5h window is known.
    pub resets_at_5h: Option<String>,
    /// `"5h"` | `"7d"` | `null` — which window a `wait` verdict is waiting on.
    #[serde(default, deserialize_with = "known_window")]
    pub wait_window: Option<WindowKind>,
    /// RFC3339 of the snapshot this verdict was computed from, or `null`.
    pub observed_at: Option<String>,
    /// Provider carrying launches for this tick when multi-provider routing is active.
    #[serde(default)]
    pub active_provider: Option<String>,
    /// Primary provider skipped in favor of `active_provider` during an active fallback.
    #[serde(default)]
    pub fallback_from: Option<String>,
    /// Per-provider breakdown across the routing chain evaluated for this tick.
    #[serde(default)]
    pub providers: Vec<ProviderBudgetState>,
}

/// An unknown window label reads as `None` so the rest of the state still loads.
fn known_window<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<WindowKind>, D::Error> {
    let label = Option::<String>::deserialize(deserializer)?;
    Ok(label.and_then(|label| {
        [WindowKind::FiveHour, WindowKind::SevenDay]
            .into_iter()
            .find(|window| window.short_key() == label)
    }))
}

/// The wire form of [`DispatcherState::mode`]: the label, else an empty string.
mod mode_text {
    use super::DispatcherMode;
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(
        mode: &Option<DispatcherMode>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(mode.map_or("", DispatcherMode::as_str))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Option<DispatcherMode>, D::Error> {
        String::deserialize(deserializer).map(|label| DispatcherMode::from_label(&label))
    }
}

/// The wire form of [`BudgetState::verdict`]: the label, else an empty string.
mod verdict_text {
    use super::VerdictKind;
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(
        verdict: &Option<VerdictKind>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(verdict.map_or("", VerdictKind::as_str))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Option<VerdictKind>, D::Error> {
        String::deserialize(deserializer).map(|label| VerdictKind::from_label(&label))
    }
}

#[cfg(test)]
#[path = "../tests/unit/dispatcher_state_tests.rs"]
mod tests;
