use super::PlatformReport;
use serde::Serialize;

/// The reports of every platform a run covered; `ok` when all are.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TestRunSummary {
    pub ok: bool,
    pub reports: Vec<PlatformReport>,
}
