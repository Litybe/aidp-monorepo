//! A flow run as `GET /api/flows/:key` serves it: serialized `FlowState` (snake_case) + repo/inbox/sessions/pr.
use serde::Deserialize;
use serde_json::Value;
use std::collections::HashMap;

/// `status`: pending | running | waiting_human | waiting_external | done | skipped | failed | escalated.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct StepState {
    pub status: String,
    pub reason: Option<String>,
    pub detail: Option<String>,
    pub outputs: HashMap<String, Value>,
    pub iteration: u32,
    pub started_at: Option<String>,
    pub finished_at: Option<String>,
    pub phase: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct StepDef {
    pub id: String,
    pub kind: Option<String>,
    pub phase: Option<String>,
    pub prompt: Option<String>,
    pub choices: Vec<String>,
    pub body: Vec<StepDef>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct FlowDef {
    pub id: String,
    pub version: u32,
    pub steps: Vec<StepDef>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct FlowInboxItem {
    pub id: String,
    pub step: String,
    pub iteration: u32,
    pub prompt: Option<String>,
    pub choices: Vec<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct FlowPr {
    pub number: u64,
    pub url: Option<String>,
    pub repository: Option<String>,
}

/// `status`: running | paused | pausing | waiting_human | waiting_external | done | failed | escalated | aborted.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct FlowRun {
    pub key: String,
    pub def: FlowDef,
    pub status: String,
    pub current: Option<String>,
    pub steps: HashMap<String, StepState>,
    pub started_at: Option<String>,
    pub ended_at: Option<String>,
    pub repo: Option<String>,
    pub inbox: Vec<FlowInboxItem>,
    /// Effect id `<step>:<iteration>:start_pipeline` to native run id or session id.
    pub sessions: HashMap<String, String>,
    pub pr: Option<FlowPr>,
}
