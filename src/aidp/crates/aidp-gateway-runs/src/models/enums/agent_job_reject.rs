use crate::models::constants::native_reject::{AGENT_JOB_ILLEGAL_CODE, AGENT_JOB_TERMINAL_CODE};

/// Why the agent job machine refused an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentJobReject {
    /// The job is cancelled or consumed.
    Terminal,
    /// The event is not allowed from this non-final phase.
    Illegal,
}

impl AgentJobReject {
    /// The stable machine code of the refusal.
    pub const fn code(self) -> &'static str {
        match self {
            AgentJobReject::Terminal => AGENT_JOB_TERMINAL_CODE,
            AgentJobReject::Illegal => AGENT_JOB_ILLEGAL_CODE,
        }
    }
}
