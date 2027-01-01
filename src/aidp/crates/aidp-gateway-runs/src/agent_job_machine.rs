//! The pure agent job machine: phase transitions and the failures they request.

use crate::models::enums::AgentJobPhase::{self, Cancelled, Claimed, Consumed, Done, Pending};
use crate::models::enums::{AgentJobEffect, AgentJobEvent, AgentJobReject};
use crate::models::AgentJobMachineState;
use aidp_fsm::Machine;
use aidp_gateway_base::models::constants::agent_jobs::{
    REASON_HOST_TIMEOUT, REASON_INTERRUPTED_TWICE, REASON_NO_HOST,
};

/// Claims after which an expired lease fails the job instead of returning it to pending.
pub const MAX_CLAIMS: u32 = 2;

/// The agent job machine; see [`Machine`].
pub struct AgentJobMachine;

impl Machine for AgentJobMachine {
    type State = AgentJobMachineState;
    type Event = AgentJobEvent;
    type Effect = AgentJobEffect;
    type Reject = AgentJobReject;

    fn advance(
        state: AgentJobMachineState,
        event: AgentJobEvent,
    ) -> Result<(AgentJobMachineState, Vec<AgentJobEffect>), AgentJobReject> {
        use AgentJobEvent as E;
        let at = |phase: AgentJobPhase| AgentJobMachineState { phase, ..state };
        let moved = |phase| Ok((at(phase), Vec::new()));
        let failed = |reason| Ok((at(Done), vec![AgentJobEffect::Fail(reason)]));
        match (state.phase, event) {
            (Pending, E::Claimed) => Ok((
                AgentJobMachineState {
                    phase: Claimed,
                    claims: state.claims + 1,
                    ..state
                },
                Vec::new(),
            )),
            (Claimed, E::LeaseExpired) if state.claims >= MAX_CLAIMS => {
                failed(REASON_INTERRUPTED_TWICE)
            }
            (Claimed, E::LeaseExpired) => Ok((
                AgentJobMachineState {
                    phase: Pending,
                    resumed: true,
                    ..state
                },
                Vec::new(),
            )),
            (Claimed, E::HostTimedOut) => failed(REASON_HOST_TIMEOUT),
            (Pending, E::NoHost) => failed(REASON_NO_HOST),
            (Claimed, E::Delivered) => moved(Done),
            (Pending | Claimed, E::CancelRequested) => moved(Cancelled),
            (Done | Consumed, E::Consumed) => moved(Consumed),
            _ if state.phase.is_terminal() => Err(AgentJobReject::Terminal),
            _ => Err(AgentJobReject::Illegal),
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/agent_job_machine_tests.rs"]
mod tests;
