use super::editor_refresh_report::EditorRefreshReport;
use super::enums::UnitySyncMode;
use serde::Serialize;

/// What `sync_project` found and did; `blocked` lists the files that stopped it.
#[derive(Debug, Clone, Serialize)]
pub struct UnitySyncReport {
    pub passed: bool,
    pub mode: UnitySyncMode,
    #[serde(rename = "ref")]
    pub target_ref: Option<String>,
    pub head_sha: Option<String>,
    pub committed_meta: Vec<String>,
    pub discarded: Vec<String>,
    pub blocked: Vec<String>,
    pub editor_refresh: EditorRefreshReport,
    pub error: Option<String>,
}

impl UnitySyncReport {
    pub fn new(mode: UnitySyncMode, target_ref: Option<String>) -> Self {
        UnitySyncReport {
            passed: false,
            mode,
            target_ref,
            head_sha: None,
            committed_meta: Vec::new(),
            discarded: Vec::new(),
            blocked: Vec::new(),
            editor_refresh: EditorRefreshReport::default(),
            error: None,
        }
    }
}
