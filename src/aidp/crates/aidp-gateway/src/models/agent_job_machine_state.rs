use crate::models::enums::AgentJobPhase;

/// What the agent job machine needs to decide: the phase, the claims taken and the resume mark.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AgentJobMachineState {
    pub phase: AgentJobPhase,
    pub claims: u32,
    pub resumed: bool,
}
