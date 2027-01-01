use crate::models::run_state::RunState;

/// A run as the database stores it: the full state plus the columns queries use.
#[derive(Debug, Clone)]
pub struct RunRecord {
    pub state: RunState,
    /// JSON of the daemon's view of a native run; `None` for a run no daemon drives.
    pub native: Option<String>,
    pub status: String,
    pub is_final: bool,
    pub revision: i64,
    pub updated_at_ms: i64,
    /// JSON of the Pixellab usage summary recorded for the run, if any.
    pub pixellab: Option<String>,
    /// JSON of the last Pixellab balance a stage of the run recorded, if any.
    pub pixellab_balance: Option<String>,
    /// True once the heavy detail of the final run was purged; the state is then a slim copy.
    pub detail_purged: bool,
}

/// What a daemon-driven run adds to a state save: the view JSON and the columns it decides.
#[derive(Debug, Clone)]
pub struct NativeColumns {
    pub status: String,
    pub is_final: bool,
    pub ended_at: Option<String>,
    pub json: String,
}

/// Selection of runs for [`crate::run::list`]; every field narrows the result.
#[derive(Debug, Clone, Default)]
pub struct RunFilter {
    pub repo: Option<String>,
    pub feature: Option<String>,
    pub run_dir: Option<String>,
    pub workspace_root: Option<String>,
    pub mode: Option<String>,
    pub only_open: bool,
    pub with_native: bool,
    pub limit: Option<usize>,
}
