use serde::{Deserialize, Serialize};

/// Where an agent job is in its life.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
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

    /// True while the job still waits for a host or runs on one.
    pub const fn is_open(self) -> bool {
        matches!(self, AgentJobPhase::Pending | AgentJobPhase::Claimed)
    }

    /// True once no event can move the job any more.
    pub const fn is_terminal(self) -> bool {
        matches!(self, AgentJobPhase::Consumed | AgentJobPhase::Cancelled)
    }
}
