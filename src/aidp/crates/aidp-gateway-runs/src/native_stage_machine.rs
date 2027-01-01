//! The pure native stage machine: row status transitions and the effects they request.

use crate::models::enums::{StageMachineEffect, StageMachineEvent, StageMachineReject};
use crate::models::NativeStageMachineState;
use aidp_fsm::Machine;
use aidp_gateway_base::models::enums::native_stage_status::NativeStageStatus::{
    self, Cancelled, Done, Failed, Pending, Running, Skipped,
};

/// The native stage machine; see [`Machine`].
pub struct NativeStageMachine;

impl Machine for NativeStageMachine {
    type State = NativeStageMachineState;
    type Event = StageMachineEvent;
    type Effect = StageMachineEffect;
    type Reject = StageMachineReject;

    fn advance(
        state: NativeStageMachineState,
        event: StageMachineEvent,
    ) -> Result<(NativeStageMachineState, Vec<StageMachineEffect>), StageMachineReject> {
        use StageMachineEvent as E;
        let at = |status: NativeStageStatus| NativeStageMachineState { status, ..state };
        let moved = |status| Ok((at(status), Vec::new()));
        match (state.status, event) {
            (Pending | Running, E::Began) => moved(Running),
            (Running, E::Settled) => Ok((at(Done), vec![StageMachineEffect::RecordUsage])),
            (Pending | Running | Done | Failed, E::Failed) => moved(Failed),
            (Running, E::Cancelled) => moved(Cancelled),
            (Pending | Running | Failed | Cancelled, E::Skipped) => moved(Skipped),
            (Pending, E::Completed) => moved(Done),
            (_, E::Reset) => Ok((
                NativeStageMachineState {
                    status: Pending,
                    resumed: false,
                },
                Vec::new(),
            )),
            (Running, E::DaemonRestarted) if state.resumed => moved(Failed),
            (Running, E::DaemonRestarted) => Ok((
                NativeStageMachineState {
                    status: Pending,
                    resumed: true,
                },
                vec![StageMachineEffect::RunAgain],
            )),
            _ => Err(StageMachineReject::Illegal),
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/native_stage_machine_tests.rs"]
mod tests;
