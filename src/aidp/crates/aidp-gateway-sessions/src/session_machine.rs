//! The pure session machine: status transitions and the effects they request.

#[cfg(test)]
use crate::models::constants::session_reject::{SESSION_ILLEGAL_CODE, SESSION_TERMINAL_CODE};
use crate::models::enums::SessionStatus::{
    Cancelled, Cancelling, Done, Failed, Idle, Orphaned, Queued, Running, Starting, WaitingUser,
};
use crate::models::enums::{SessionEffect, SessionEvent, SessionReject, SessionStatus};
use crate::models::SessionMachineState;
use aidp_fsm::Machine;

/// The session machine; see [`Machine`].
pub struct SessionMachine;

fn at(status: SessionStatus, state: SessionMachineState) -> SessionMachineState {
    SessionMachineState { status, ..state }
}

impl Machine for SessionMachine {
    type State = SessionMachineState;
    type Event = SessionEvent;
    type Effect = SessionEffect;
    type Reject = SessionReject;

    fn advance(
        state: SessionMachineState,
        event: SessionEvent,
    ) -> Result<(SessionMachineState, Vec<SessionEffect>), SessionReject> {
        use SessionEvent as E;
        let live = matches!(state.status, Starting | Running | WaitingUser | Idle);
        let ended = |status| (at(status, state), vec![SessionEffect::NotifyEnded(status)]);
        let moved = |status| (at(status, state), Vec::new());
        let outcome = match (state.status, event) {
            (Queued, E::Launch) => (at(Starting, state), vec![SessionEffect::SpawnAgent]),
            (Starting, E::Started) => moved(Running),
            (Running | WaitingUser | Idle, E::QuestionAsked) => moved(WaitingUser),
            (WaitingUser, E::QuestionAnswered) => moved(Running),
            (Running | Idle, E::TurnEnded) => moved(Idle),
            (Idle, E::MessageSent) => moved(Running),
            (Cancelling, E::Exited { .. }) => ended(Cancelled),
            (Cancelling, E::Cancel) => (at(Cancelling, state), vec![SessionEffect::KillAgent]),
            (Cancelling, E::DaemonRestarted { .. }) => ended(Orphaned),
            (_, E::Exited { success }) if live => ended(if success { Done } else { Failed }),
            (Queued, E::Cancel) => ended(Cancelled),
            (Queued | Starting, E::LaunchFailed) => ended(Failed),
            (_, E::Cancel) if live => (at(Cancelling, state), vec![SessionEffect::KillAgent]),
            (_, E::DaemonRestarted { resumable }) if live => {
                if resumable && !state.resumed {
                    (
                        SessionMachineState {
                            status: Queued,
                            resumed: true,
                        },
                        Vec::new(),
                    )
                } else {
                    ended(Orphaned)
                }
            }
            (Running | WaitingUser | Idle, E::TurnCompleted) => (
                SessionMachineState {
                    resumed: false,
                    ..state
                },
                Vec::new(),
            ),
            (Queued, E::DaemonRestarted { .. }) => moved(Queued),
            (Done | Failed | Cancelled | Orphaned, E::Relaunched) => (
                SessionMachineState {
                    status: Queued,
                    resumed: true,
                },
                Vec::new(),
            ),
            _ if state.status.is_final() => return Err(SessionReject::Terminal),
            _ => return Err(SessionReject::Illegal),
        };
        Ok(outcome)
    }
}

#[cfg(test)]
#[path = "../tests/unit/session_machine_tests.rs"]
mod tests;
