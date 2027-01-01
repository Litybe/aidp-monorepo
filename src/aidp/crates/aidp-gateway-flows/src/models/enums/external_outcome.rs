/// The outcome an external caller reports for a job.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExternalOutcome {
    Ok,
    Skipped,
    WaitingExternal,
    TechnicalError,
    BusinessError,
    Satisfied,
    Pending,
}

impl ExternalOutcome {
    /// The outcome named by `text`, `None` when unknown.
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "ok" => Some(ExternalOutcome::Ok),
            "skipped" => Some(ExternalOutcome::Skipped),
            "waiting_external" => Some(ExternalOutcome::WaitingExternal),
            "technical_error" => Some(ExternalOutcome::TechnicalError),
            "business_error" => Some(ExternalOutcome::BusinessError),
            "satisfied" => Some(ExternalOutcome::Satisfied),
            "pending" => Some(ExternalOutcome::Pending),
            _ => None,
        }
    }

    /// True for the two outcomes of a wait probe.
    pub const fn is_probe(self) -> bool {
        matches!(self, ExternalOutcome::Satisfied | ExternalOutcome::Pending)
    }
}
