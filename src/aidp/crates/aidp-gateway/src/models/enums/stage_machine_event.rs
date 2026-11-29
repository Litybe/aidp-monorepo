/// What happened to a native stage row, the input of the stage machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StageMachineEvent {
    /// A session was about to start for the row.
    Began,
    /// The reply of the row was accepted.
    Settled,
    /// The row failed with a reason a human reads.
    Failed,
    /// The session of the row was cancelled.
    Cancelled,
    /// The row was skipped: false condition, failed dependency or a human's choice.
    Skipped,
    /// A loop container ended without a session of its own.
    Completed,
    /// The row goes back to pending for a retry or the next loop iteration.
    Reset,
    /// The daemon restarted while the row was running.
    DaemonRestarted,
}

impl StageMachineEvent {
    /// Every event, in code order.
    pub const ALL: [StageMachineEvent; 8] = [
        StageMachineEvent::Began,
        StageMachineEvent::Settled,
        StageMachineEvent::Failed,
        StageMachineEvent::Cancelled,
        StageMachineEvent::Skipped,
        StageMachineEvent::Completed,
        StageMachineEvent::Reset,
        StageMachineEvent::DaemonRestarted,
    ];

    /// The stable journal number of the event; never renumber.
    pub const fn code(self) -> u8 {
        match self {
            StageMachineEvent::Began => 1,
            StageMachineEvent::Settled => 2,
            StageMachineEvent::Failed => 3,
            StageMachineEvent::Cancelled => 4,
            StageMachineEvent::Skipped => 5,
            StageMachineEvent::Completed => 6,
            StageMachineEvent::Reset => 7,
            StageMachineEvent::DaemonRestarted => 8,
        }
    }

    /// The event journaled under `code`, if any.
    pub fn from_code(code: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|event| event.code() == code)
    }
}
