//! `dispatcher.json`'s CANONICAL writer shape (in the state directory)
//! (F-review__review_maintainability-4): what `aidp-gateway`'s dispatcher
//! actually writes, every tick.
//!
//! This is one of two distinct Rust shapes for that same JSON file, and
//! that duplication is deliberate, not a bug:
//! - **this module** is the writer's always-populated shape — every field
//!   is always serialized (no `skip_serializing_if` anywhere), because the
//!   dispatcher itself constructs a complete value every time it writes.
//! - `crate::index`'s private `DispatcherState` (and its `DispatcherSlots`
//!   / `DispatcherRunning` / `DispatcherLastPlan` / `DispatcherSkip`
//!   satellites) is a SEPARATE, deliberately tolerant reader shape: every
//!   field `#[serde(default)]`, several typed `Option<DateTime<Utc>>` where
//!   this module has a plain `String` — by its own doc comment, resilient
//!   to a partial write, or an older or newer daemon, on purpose.
//!
//! Unifying them into one type would either lose the reader's partial-write
//! tolerance or force the writer's always-present fields into `Option`
//! everywhere. Instead, THIS module is the one canonical home for the
//! writer's shape — `aidp-gateway::dispatcher` imports it rather than
//! redeclaring it — and `index.rs`'s round-trip test
//! (`writer_shape_round_trips_through_the_tolerant_reader`) proves the two
//! shapes still agree on the wire.

use crate::budget::WindowKind;
use crate::models::enums::dispatcher_mode::DispatcherMode;
use crate::models::enums::verdict_kind::VerdictKind;
use serde::{Deserialize, Deserializer, Serialize};

/// `dispatcher.json`'s exact shape — a contract shared
/// with `docs/gateway-api.md`. Every field is
/// always serialized (no `skip_serializing_if` anywhere in this shape) so
/// the key set never varies with the values — see
/// `dispatcher_state_shape_is_stable` in `aidp-gateway::dispatcher`'s tests.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DispatcherState {
    /// `None`, written as an empty string, before a first tick or for an unknown label.
    #[serde(with = "mode_text")]
    pub mode: Option<DispatcherMode>,
    pub paused: bool,
    /// `null` until lot 10a's budget guard can set it.
    pub wait_until: Option<String>,
    pub last_tick_at: String,
    pub last_reason: String,
    pub slots: SlotsState,
    pub running: Vec<RunningEntry>,
    pub last_plan: LastPlan,
    /// Lot 10a's budget verdict as of the last tick. `#[serde(default)]` so a
    /// `dispatcher.json` written by lot 9a (which had no such key) still
    /// deserializes on daemon restart instead of silently falling back to
    /// `DispatcherState::default()` and forgetting an in-flight wait.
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

/// Lot 10a's flat, always-populated budget verdict — the wire shape shared
/// by the dispatcher that writes it, `index.rs`'s tolerant reader (renders
/// the dashboard), and `GET /api/dispatcher`. Do not rename or
/// reorder a field: all three agree on this exact key set, pinned below by
/// `budget_state_key_set_is_stable`. The rich `budget::Verdict` -> this flat
/// struct conversion lives in `aidp-gateway`, not here — this module stays a
/// plain serializable shape with no logic.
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
