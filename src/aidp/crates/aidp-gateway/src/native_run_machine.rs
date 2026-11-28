//! The pure native run machine: status transitions and the effects they request.

use crate::models::enums::native_run_status::NativeRunStatus::{
    self, Cancelled, Done, Failed, Paused, Pending, Running, WaitingGate,
};
use crate::models::enums::{RunMachineEffect, RunMachineEvent, RunMachineReject};
use aidp_fsm::Machine;

/// The native run machine; see [`Machine`].
pub struct NativeRunMachine;

impl Machine for NativeRunMachine {
    type State = NativeRunStatus;
    type Event = RunMachineEvent;
    type Effect = RunMachineEffect;
    type Reject = RunMachineReject;

    fn advance(
        state: NativeRunStatus,
        event: RunMachineEvent,
    ) -> Result<(NativeRunStatus, Vec<RunMachineEffect>), RunMachineReject> {
        use RunMachineEvent as E;
        let moved = |status| Ok((status, Vec::new()));
        let ended = |status| Ok((status, vec![RunMachineEffect::RecordEnded]));
        match (state, event) {
            (Pending | Running | WaitingGate, E::Started) => moved(Running),
            (Paused, E::Resumed) => moved(Running),
            (Running | WaitingGate, E::GateReached) => moved(WaitingGate),
            (Running | WaitingGate | Paused, E::GateApproved) => moved(Running),
            (Running | WaitingGate | Paused, E::Halted) => moved(Paused),
            (Running, E::Finished) => ended(Done),
            (Pending | Running | WaitingGate | Paused, E::Failed) => ended(Failed),
            (Pending | Running | WaitingGate | Paused, E::Cancelled) => ended(Cancelled),
            _ if state.is_terminal() => Err(RunMachineReject::Terminal),
            _ => Err(RunMachineReject::Illegal),
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/native_run_machine_tests.rs"]
mod tests;
