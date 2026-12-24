/// Where an agent job stands for its machine: the persisted state plus whether its verdict was read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentJobPhase {
    Pending,
    Claimed,
    Done,
    /// The run thread read the verdict of the done job.
    Consumed,
    Cancelled,
}

impl AgentJobPhase {
    /// Every phase, in code order.
    pub const ALL: [AgentJobPhase; 5] = [
        AgentJobPhase::Pending,
        AgentJobPhase::Claimed,
        AgentJobPhase::Done,
        AgentJobPhase::Consumed,
        AgentJobPhase::Cancelled,
    ];

    /// True once no event can move the job any more.
    pub const fn is_terminal(self) -> bool {
        matches!(self, AgentJobPhase::Consumed | AgentJobPhase::Cancelled)
    }
}
