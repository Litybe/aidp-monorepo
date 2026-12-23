/// What happened to an agent job, the input of the agent job machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentJobEvent {
    /// A host took the job for a lease.
    Claimed,
    /// The lease ran out: the job returns to pending once, then fails.
    LeaseExpired,
    /// The claimed session outlived its timeout.
    HostTimedOut,
    /// No host claimed the job in time.
    NoHost,
    /// The claiming host posted its result.
    Delivered,
    /// The run was cancelled or shut down.
    CancelRequested,
    /// The run thread read the verdict.
    Consumed,
}

impl AgentJobEvent {
    /// Every event, in code order.
    pub const ALL: [AgentJobEvent; 7] = [
        AgentJobEvent::Claimed,
        AgentJobEvent::LeaseExpired,
        AgentJobEvent::HostTimedOut,
        AgentJobEvent::NoHost,
        AgentJobEvent::Delivered,
        AgentJobEvent::CancelRequested,
        AgentJobEvent::Consumed,
    ];
}
