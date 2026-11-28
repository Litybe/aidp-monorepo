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
    pub session_id: Option<String>,
    /// Why the step asks: verdict, spec issues, blocked reason, escalations… (optional, shape not fixed).
    pub context: Option<Value>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct FlowPr {
    pub number: u64,
    pub url: Option<String>,
    pub repository: Option<String>,
}
