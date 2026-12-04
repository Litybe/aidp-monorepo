//! Shapes read by the issue page only (PR, cost detail, session record, doctor, journal, ordered flow).
use super::{FlowDef, FlowInboxItem, FlowPr, RunStage, StepState};
use serde::{Deserialize, Deserializer};
use serde_json::Value;
use std::collections::HashMap;

/// A JSON object kept in document order (the daemon lists `sessions` oldest first).
#[derive(Debug, Clone, Default)]
pub struct Pairs(pub Vec<(String, String)>);

impl<'de> Deserialize<'de> for Pairs {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> serde::de::Visitor<'de> for V {
            type Value = Pairs;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("an object")
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(self, mut m: A) -> Result<Pairs, A::Error> {
                let mut out = Vec::new();
                while let Some((k, v)) = m.next_entry::<String, Value>()? {
                    if let Value::String(v) = v {
                        out.push((k, v));
                    }
                }
                Ok(Pairs(out))
            }
            fn visit_unit<E>(self) -> Result<Pairs, E> {
                Ok(Pairs::default())
            }
        }
        d.deserialize_any(V)
    }
}

/// `GET /api/flows/:key` with `sessions` in order (effect id `<step>:<iteration>:start_pipeline` to run id).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct IssueFlow {
    pub key: String,
    pub def: FlowDef,
    pub status: String,
    pub current: Option<String>,
    pub steps: HashMap<String, StepState>,
    pub started_at: Option<String>,
    pub ended_at: Option<String>,
    pub repo: Option<String>,
    pub inbox: Vec<FlowInboxItem>,
    pub sessions: Pairs,
    pub pr: Option<FlowPr>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct PrHead {
    pub sha: Option<String>,
}

/// `GET /api/tickets/:key/pr`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct TicketPr {
    pub number: Option<u64>,
    pub url: Option<String>,
    pub state: Option<String>,
    pub additions: Option<u64>,
    pub deletions: Option<u64>,
    pub changed_files: Option<u64>,
    pub repo: Option<String>,
    pub head: Option<PrHead>,
    pub mergeable: Option<String>,
    pub merge_state_status: Option<String>,
    pub behind_by: Option<u64>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PrFileEntry {
    pub filename: String,
    pub status: String,
    pub additions: u64,
    pub deletions: u64,
    pub patch: Option<String>,
    pub previous_filename: Option<String>,
    pub sha: Option<String>,
    pub viewed: bool,
}

/// `GET /api/prs/files`: first page of 100.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PrFilesPage {
    pub files: Vec<PrFileEntry>,
    pub has_more: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct PrFileDiff {
    pub diff: String,
}

/// `GET /api/tickets/:key/cost`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct TicketCostSummary {
    pub cost_usd: Option<f64>,
    pub tokens: Option<f64>,
    pub total_tokens: Option<f64>,
    pub totals: Option<CostTotalsLoose>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CostTotalsLoose {
    pub total_tokens: Option<f64>,
}

/// Token counters and dollars of one slice of work.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CostAmount {
    pub input: f64,
    pub output: f64,
    pub cache_read: f64,
    pub cache_create: f64,
    pub total_tokens: f64,
    pub cost_usd: f64,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct StageCost {
    pub stage: String,
    pub agent: Option<String>,
    #[serde(flatten)]
    pub amount: CostAmount,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PixellabRun {
    pub generations: u64,
    pub spent: Option<f64>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RunCost {
    pub run_id: String,
    pub pipeline_id: String,
    pub started_at: Option<String>,
    pub stages: Vec<StageCost>,
    pub pixellab: Option<PixellabRun>,
    #[serde(flatten)]
    pub amount: CostAmount,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CostGroup {
    pub key: String,
    #[serde(flatten)]
    pub amount: CostAmount,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PixellabTotal {
    pub generations: u64,
    pub credits: Option<f64>,
}

/// `GET /api/tickets/:key/cost/detail`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct IssueCost {
    pub totals: CostAmount,
    pub runs: Vec<RunCost>,
    pub by_stage: Vec<CostGroup>,
    pub by_agent: Vec<CostGroup>,
    pub sessions: CostAmount,
    pub session_count: u64,
    pub pixellab: Option<PixellabTotal>,
}

/// The session record fields the activity cards read (`GET /api/sessions/:id`).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SessionRec {
    pub id: String,
    pub status: String,
    pub model: Option<String>,
    pub template_id: Option<String>,
    pub cwd: Option<String>,
    pub provider: Option<String>,
    pub provider_session_id: Option<String>,
    pub claude_session_id: Option<String>,
    pub started_at: Option<String>,
    pub ended_at: Option<String>,
    pub pending_question: Option<super::PendingQuestion>,
    pub context: Option<super::ContextUsage>,
    pub tasks: Vec<super::AgentTask>,
}

/// A run as the issue page reads it: `stages` is `None` for a plain session id.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct IssueRun {
    pub template_id: Option<String>,
    pub status: Option<String>,
    pub reason: Option<String>,
    pub pending_gate: Option<String>,
    pub started_at: Option<String>,
    pub ended_at: Option<String>,
    pub stages: Option<Vec<RunStage>>,
    pub assumptions: Vec<Value>,
}

/// One line of `GET /api/flows/:key/journal` (bare array or `{entries}`).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct JournalLine {
    pub step: Option<String>,
    pub from: Option<String>,
    pub to: Option<String>,
    pub reason: Option<String>,
    pub actor: Option<String>,
    pub time: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Journal(pub Vec<JournalLine>);

impl<'de> Deserialize<'de> for Journal {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Shape {
            Bare(Vec<JournalLine>),
            Wrapped { entries: Vec<JournalLine> },
        }
        Ok(Journal(match Shape::deserialize(d)? {
            Shape::Bare(v) | Shape::Wrapped { entries: v } => v,
        }))
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct DoctorDiagnosis {
    pub category: String,
    pub cause: String,
    pub confidence: f64,
    pub action: String,
    pub proposed_patch: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct DoctorOutcome {
    pub action: String,
    pub detail: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DoctorIncident {
    pub id: String,
    pub trigger: String,
    pub step: Option<String>,
    pub detail: String,
    pub status: String,
    pub detected_at: Option<String>,
    pub diagnosis: Option<DoctorDiagnosis>,
    pub outcome: Option<DoctorOutcome>,
    pub note: Option<String>,
}

/// `GET /api/flows/:key/doctor`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct FlowDoctor {
    pub incidents: Vec<DoctorIncident>,
}

impl SessionRec {
    /// The provider session id: the neutral key, else an older daemon's `claudeSessionId`.
    pub fn resume_id(&self) -> Option<&str> {
        self.provider_session_id
            .as_deref()
            .or(self.claude_session_id.as_deref())
    }
}
