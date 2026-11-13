/// Why the state machine refused an event. The gateway maps every variant
/// to a conflict answer: the event does not fit the run's current state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RejectReason {
    NotStarted,
    AlreadyStarted,
    NotActive,
    WrongState,
    StaleEffect,
    UnknownStep,
    InvalidChoice,
    NotPaused,
    UnknownEntry,
    /// Retry or skip aimed at a step that is not the one the run is on.
    NotCurrent,
    /// Retry or skip aimed at a step whose status leaves nothing to retry or skip.
    NotActionable,
    /// Skip aimed at a human step whose approval precedes a merge.
    HumanGate,
}

impl RejectReason {
    /// The stable machine code of the refusal.
    pub fn code(self) -> &'static str {
        match self {
            RejectReason::NotStarted => "run_not_started",
            RejectReason::AlreadyStarted => "run_already_started",
            RejectReason::NotActive => "run_not_active",
            RejectReason::WrongState => "wrong_state",
            RejectReason::StaleEffect => "stale_effect",
            RejectReason::UnknownStep => "unknown_step",
            RejectReason::InvalidChoice => "invalid_choice",
            RejectReason::NotPaused => "run_not_paused",
            RejectReason::UnknownEntry => "unknown_entry",
            RejectReason::NotCurrent => "step_not_current",
            RejectReason::NotActionable => "step_not_actionable",
            RejectReason::HumanGate => "human_gate_skip_refused",
        }
    }
}
