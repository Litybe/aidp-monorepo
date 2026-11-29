/// What happened to a native run, the input of the run machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunMachineEvent {
    /// The executor began or took the run up again after a restart.
    Started,
    /// A human retried or skipped a paused run.
    Resumed,
    /// A stage stopped before its gate.
    GateReached,
    /// The gate the run waited at was approved.
    GateApproved,
    /// A stage failed or a loop did not converge: the run waits for a human.
    Halted,
    /// Every stage went through.
    Finished,
    /// The executor failed with an error or a panic.
    Failed,
    /// The run was cancelled.
    Cancelled,
}

impl RunMachineEvent {
    /// Every event, in code order.
    pub const ALL: [RunMachineEvent; 8] = [
        RunMachineEvent::Started,
        RunMachineEvent::Resumed,
        RunMachineEvent::GateReached,
        RunMachineEvent::GateApproved,
        RunMachineEvent::Halted,
        RunMachineEvent::Finished,
        RunMachineEvent::Failed,
        RunMachineEvent::Cancelled,
    ];

    /// The stable journal number of the event; never renumber.
    pub const fn code(self) -> u8 {
        match self {
            RunMachineEvent::Started => 1,
            RunMachineEvent::Resumed => 2,
            RunMachineEvent::GateReached => 3,
            RunMachineEvent::GateApproved => 4,
            RunMachineEvent::Halted => 5,
            RunMachineEvent::Finished => 6,
            RunMachineEvent::Failed => 7,
            RunMachineEvent::Cancelled => 8,
        }
    }

    /// The event journaled under `code`, if any.
    pub fn from_code(code: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|event| event.code() == code)
    }
}
