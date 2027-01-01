use crate::models::enums::session_outcome::SessionOutcome;
use aidp_core::models::run_state::StageUsage;

/// A finished [`SessionOutcome`] with the usage and duration of the sessions behind it.
#[derive(Debug)]
pub struct SessionRun {
    pub outcome: SessionOutcome,
    pub usage: Option<StageUsage>,
    pub duration_ms: u64,
}
