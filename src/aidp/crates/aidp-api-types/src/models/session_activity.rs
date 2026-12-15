use serde::{Deserialize, Serialize};

/// A sub-agent still running in a session.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SessionSubagent {
    /// Tool-use id (`<id>#<n>` for the n-th task of a `delegate_task`).
    pub id: String,
    /// `task` (Claude `Task`/`Agent`) or `delegate` (Hermes `delegate_task`).
    pub kind: String,
    pub label: String,
    /// Epoch milliseconds the sub-agent started at.
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub started_at: Option<u64>,
    /// Tool-use id of the sub-agent that launched this one.
    pub parent_id: Option<String>,
    /// Model the sub-agent runs on, when known.
    #[serde(default)]
    pub model: Option<String>,
    /// Reasoning effort of the sub-agent, when known.
    #[serde(default)]
    pub effort: Option<String>,
    /// Live transcript file of the sub-agent (Hermes `live_transcripts`), when known.
    #[serde(default)]
    pub transcript_path: Option<String>,
}

/// A workflow run launched by the session that is still running.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SessionBackground {
    pub run_id: String,
    pub label: String,
    pub status: String,
    /// Last progress line (`agent [phase] status`).
    pub progress: Option<String>,
}

/// What runs inside a session right now: sub-agents and background workflow runs.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SessionActivity {
    pub subagents: Vec<SessionSubagent>,
    pub background: Vec<SessionBackground>,
    pub total: u32,
}
