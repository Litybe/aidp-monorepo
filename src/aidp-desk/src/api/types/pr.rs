//! Shapes of the `prs/*` routes read by the PR tab, the board cards and the attention dot.
use serde::Deserialize;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct PrRef {
    #[serde(rename = "ref")]
    pub name: String,
    pub sha: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct CheckRun {
    pub name: String,
    pub status: String,
    pub conclusion: Option<String>,
    pub url: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct PrChecks {
    pub verdict: String,
    pub runs: Vec<CheckRun>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct PrReview {
    pub decision: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct GateItem {
    pub id: String,
    pub ok: bool,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct PrGate {
    pub ok: bool,
    pub reason: Option<String>,
    pub items: Vec<GateItem>,
}

/// The merge facts of `GET /api/prs/status` (also the `status` of `GET /api/prs/detail`).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PrStatus {
    pub url: Option<String>,
    pub title: String,
    pub state: String,
    pub is_draft: bool,
    pub head: PrRef,
    pub base: PrRef,
    pub author: String,
    pub viewer: String,
    pub review: PrReview,
    pub checks: PrChecks,
    pub mergeable: String,
    pub behind_by: Option<u64>,
    pub gate: PrGate,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct PrPoint {
    pub id: String,
    pub body: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PrComment {
    pub id: u64,
    pub author: String,
    pub bot: bool,
    pub created_at: String,
    pub url: Option<String>,
    pub points: Vec<PrPoint>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PrReviewEntry {
    pub id: u64,
    pub author: String,
    pub state: String,
    pub submitted_at: String,
    pub points: Vec<PrPoint>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct ThreadComment {
    pub author: String,
    pub body: String,
    #[serde(rename = "createdAt")]
    pub created_at: String,
    #[serde(rename = "databaseId")]
    pub database_id: Option<u64>,
    pub diff_hunk: Option<String>,
    #[serde(rename = "isMine")]
    pub is_mine: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct PrThread {
    pub thread_id: String,
    pub path: Option<String>,
    pub line: Option<u64>,
    pub is_resolved: bool,
    pub is_outdated: bool,
    pub comments: Vec<ThreadComment>,
}

/// `GET /api/prs/detail`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct PrDetail {
    pub status: PrStatus,
    pub comments: Vec<PrComment>,
    pub reviews: Vec<PrReviewEntry>,
    pub threads: Vec<PrThread>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct AttentionItem {
    pub fingerprint: String,
    pub repo: String,
    pub number: u64,
    pub signal: String,
}

/// `GET /api/prs/attention`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Attention {
    pub items: Vec<AttentionItem>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct SquadFlow {
    pub key: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct SquadPr {
    pub repo: String,
    pub number: u64,
    pub flow: Option<SquadFlow>,
}

/// `GET /api/prs`: only what maps a PR to its ticket.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct SquadPrs {
    pub prs: Vec<SquadPr>,
}
