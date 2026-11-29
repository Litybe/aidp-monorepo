/// A run as its row columns and daemon view show it, without the stored state document.
#[derive(Debug, Clone)]
pub struct RunSummary {
    pub run_id: String,
    pub pipeline_id: String,
    pub repo: Option<String>,
    pub feature: Option<String>,
    pub status: String,
    pub is_final: bool,
    pub revision: i64,
    pub updated_at_ms: i64,
    pub started_at: String,
    pub ended_at_ms: Option<i64>,
    pub cost_usd: Option<f64>,
    pub tokens_billable: Option<i64>,
    pub vault_root: Option<String>,
    /// JSON of the daemon's view of a native run, its launch request included; `None` for a run no daemon drives.
    pub native: Option<String>,
    /// True once the heavy detail of the final run was purged.
    pub detail_purged: bool,
}
