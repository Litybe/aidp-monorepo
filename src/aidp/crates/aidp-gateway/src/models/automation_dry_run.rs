use crate::automations::TraceStep;
use serde::Serialize;

/// Reply of the automation dry-run.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AutomationDryRun<'a> {
    pub automation_id: &'a str,
    pub name: &'a str,
    pub dry_run: bool,
    pub would_run: bool,
    pub status: String,
    pub trace: Vec<TraceStep>,
}
