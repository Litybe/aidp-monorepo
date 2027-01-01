use crate::health::WorktreeSweepReport;
use serde::Serialize;

/// The `POST /api/health/cleanup` body.
#[derive(Serialize)]
pub struct CleanupReport<'a> {
    pub count: usize,
    pub ok: bool,
    pub purged: &'a [String],
    pub worktrees: &'a WorktreeSweepReport,
}
