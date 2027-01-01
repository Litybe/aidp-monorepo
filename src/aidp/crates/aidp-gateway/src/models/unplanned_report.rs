use aidp_tickets::dispatcher_state::SkippedEntry;
use serde::Serialize;

/// The plan when no vault is configured.
#[derive(Serialize)]
pub struct UnplannedReport {
    pub mode: &'static str,
    pub launches: Vec<String>,
    pub skipped: Vec<SkippedEntry>,
}
