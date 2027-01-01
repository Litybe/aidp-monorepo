//! Deterministic recognition of passing faults: the doctor repairs them without a model.
//! Text matching on the failure reasons of a run, never on the prose of an accepted-format reply.

use aidp_agents::has_quota_marker;
use aidp_agents::models::constants::routing::GENERIC_QUOTA_MARKERS;

use crate::models::enums::DoctorCategory;
use crate::models::native_run_view::NativeRunView;
use crate::native_runs::reply::{holds_envelope, REPLY_FILE};

/// A passing fault the doctor resumes without investigating.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transient {
    /// `CONNECT_TIMEOUT`, `MCP server … connection timed out`.
    McpConnect,
    /// The Unity compile gate timed out.
    UnityCompile,
    /// A Unity test lane (PlayMode) timed out: the test hangs, a retry loops.
    UnityTestLane,
    /// The agent session was lost.
    SessionLost,
    /// The provider is overloaded or the rate limit was hit.
    ApiOverload,
}

impl Transient {
    /// The category the incident is filed under.
    pub const fn category(self) -> DoctorCategory {
        match self {
            Self::McpConnect => DoctorCategory::McpConnectTimeout,
            Self::UnityCompile => DoctorCategory::UnityCompileTimeout,
            Self::UnityTestLane => DoctorCategory::ProductBug,
            Self::SessionLost => DoctorCategory::SessionLost,
            Self::ApiOverload => DoctorCategory::ApiOverloaded,
        }
    }

    /// One line for the incident's note.
    pub const fn describe(self) -> &'static str {
        match self {
            Self::McpConnect => "MCP server connection timed out",
            Self::UnityCompile => "Unity compile gate timed out",
            Self::UnityTestLane => "PlayMode test hung: the Unity test lane timed out",
            Self::SessionLost => "agent session lost",
            Self::ApiOverload => "API overloaded or rate limited",
        }
    }
}

const UNITY_TEST_LANE: [&str; 3] = ["unity-lane", "unity_lane", "timeout unity"];
/// The real message of the compile gate (`unity_refresh`).
const COMPILE_GATE: &str = "no compile result after";

const SESSION_LOST: [&str; 5] = [
    "session lost",
    "session was lost",
    "session expired",
    "session not found",
    "no conversation found",
];
/// On top of [`GENERIC_QUOTA_MARKERS`]: a passing fault is read more loosely than a spent quota.
const API_OVERLOAD: [&str; 6] = [
    "overloaded",
    "rate limit",
    "rate_limit",
    "usage limit",
    "hit your limit",
    "status 529",
];

/// An output-contract rejection of a stage reply: never a hung test, whatever else the run text holds.
fn contract_rejection(lower: &str) -> bool {
    lower.contains("reply rejected after one repair") || lower.contains("which does not exist")
}

/// A line naming the test lane AND a timeout. The text gathers the reason plus every small reply of
/// the run, so words spread over distinct lines (a `unity_lane.py` mention here, "timeouts" in a
/// scenario note there) are not evidence of a hung lane.
fn unity_lane_timed_out(lower: &str) -> bool {
    lower.lines().any(|line| {
        (line.contains("timed out") || line.contains("timeout"))
            && !line.contains(COMPILE_GATE)
            && UNITY_TEST_LANE.iter().any(|needle| line.contains(needle))
    })
}

/// The passing fault `text` describes, if it describes one.
pub fn classify(text: &str) -> Option<Transient> {
    let lower = text.to_lowercase();
    let timed_out = lower.contains("timed out") || lower.contains("timeout");
    if lower.contains("connect_timeout")
        || (lower.contains("mcp server") && lower.contains("connection") && timed_out)
    {
        return Some(Transient::McpConnect);
    }
    if !contract_rejection(&lower) && unity_lane_timed_out(&lower) {
        return Some(Transient::UnityTestLane);
    }
    if lower.contains("compile") && timed_out && (lower.contains("gate") || lower.contains("unity"))
    {
        return Some(Transient::UnityCompile);
    }
    if SESSION_LOST.iter().any(|needle| lower.contains(needle)) {
        return Some(Transient::SessionLost);
    }
    if API_OVERLOAD.iter().any(|needle| lower.contains(needle))
        || has_quota_marker(&lower, &GENERIC_QUOTA_MARKERS)
    {
        return Some(Transient::ApiOverload);
    }
    None
}

/// The pause reason and the stage reasons of `view`.
pub fn failure_reasons(view: &NativeRunView) -> String {
    let mut text = view.reason.clone().unwrap_or_default();
    for reason in view.stages.iter().filter_map(|row| row.reason.as_deref()) {
        text.push('\n');
        text.push_str(reason);
    }
    text
}

/// [`failure_reasons`] plus each stage `reply.md` of at most `max_bytes` that holds no JSON
/// envelope: a provider error written in place of a reply, never the agent's own prose.
pub fn failure_text(view: &NativeRunView, max_bytes: u64) -> String {
    let mut text = failure_reasons(view);
    let stages = std::fs::read_dir(&view.run_dir)
        .into_iter()
        .flatten()
        .flatten();
    for reply in stages.map(|entry| entry.path().join(REPLY_FILE)) {
        let small =
            std::fs::metadata(&reply).is_ok_and(|meta| meta.is_file() && meta.len() <= max_bytes);
        if !small {
            continue;
        }
        if let Ok(body) = aidp_util::text::read_text_file(&reply) {
            if !holds_envelope(&body) {
                text.push('\n');
                text.push_str(&body);
            }
        }
    }
    text
}

/// The passing fault behind an incident of detail `detail` on run `view`.
pub fn classify_failure(
    detail: &str,
    view: Option<&NativeRunView>,
    max_bytes: u64,
) -> Option<Transient> {
    let mut text = detail.to_string();
    if let Some(view) = view {
        text.push('\n');
        text.push_str(&failure_text(view, max_bytes));
    }
    classify(&text)
}

/// True when a run of template `template` is the art pipeline's.
pub fn is_art_template(template: &str) -> bool {
    crate::models::constants::doctor::ART_TEMPLATE_PREFIXES
        .iter()
        .any(|prefix| template.starts_with(prefix))
}

#[cfg(test)]
#[path = "../../tests/unit/doctor_transient_tests.rs"]
mod tests;
