use serde::Serialize;

/// What `aidp state rebind` changed.
#[derive(Debug, Default, Serialize)]
pub struct StateRebindReport {
    pub old_root: Option<String>,
    pub new_root: String,
    pub markers_renamed: usize,
    pub runs_rewritten: usize,
    pub notes_rewritten: usize,
}
