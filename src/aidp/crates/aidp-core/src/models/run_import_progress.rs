use super::run_import_report::RunImportReport;
use serde::{Deserialize, Serialize};

/// What the batches of an unfinished run import already committed, kept in `meta` so a resumed
/// pass reports the whole import and not only its own part.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct RunImportProgress {
    pub report: RunImportReport,
    pub through: String,
}
