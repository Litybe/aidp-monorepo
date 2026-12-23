use super::*;
use SessionEffect::{KillAgent, NotifyEnded, SpawnAgent};
use SessionEvent as E;

const FINAL: [SessionStatus; 4] = [Done, Failed, Cancelled, Orphaned];
const LIVE: [SessionStatus; 4] = [Starting, Running, WaitingUser, Idle];
const EVENTS: [SessionEvent; 12] = [
    E::Launch,
    E::Started,
    E::QuestionAsked,
    E::QuestionAnswered,
    E::Exited { success: true },
    E::Cancel,
    E::DaemonRestarted { resumable: true },
    E::DaemonRestarted { resumable: false },
    E::LaunchFailed,
    E::TurnCompleted,
    E::TurnEnded,
    E::MessageSent,
];

fn state(status: SessionStatus, resumed: bool) -> SessionMachineState {
    SessionMachineState { status, resumed }
}

#[test]
fn every_listed_transition_matches_the_table() {
    let mut table = vec![
        (Queued, E::Launch, Starting, vec![SpawnAgent]),
        (Starting, E::Started, Running, vec![]),
        (Running, E::QuestionAsked, WaitingUser, vec![]),
        (WaitingUser, E::QuestionAnswered, Running, vec![]),
        (WaitingUser, E::QuestionAsked, WaitingUser, vec![]),
        (Running, E::TurnEnded, Idle, vec![]),
        (Idle, E::TurnEnded, Idle, vec![]),
        (Idle, E::MessageSent, Running, vec![]),
        (Idle, E::QuestionAsked, WaitingUser, vec![]),
        (Cancelling, E::Cancel, Cancelling, vec![KillAgent]),
        (
            Cancelling,
            E::Exited { success: true },
            Cancelled,
            vec![NotifyEnded(Cancelled)],
        ),
        (
            Cancelling,
            E::Exited { success: false },
            Cancelled,
            vec![NotifyEnded(Cancelled)],
        ),
        (
            Cancelling,
            E::DaemonRestarted { resumable: true },
            Orphaned,
            vec![NotifyEnded(Orphaned)],
        ),
        (Queued, E::Cancel, Cancelled, vec![NotifyEnded(Cancelled)]),
        (Queued, E::LaunchFailed, Failed, vec![NotifyEnded(Failed)]),
        (Starting, E::LaunchFailed, Failed, vec![NotifyEnded(Failed)]),
        (
            Queued,
            E::DaemonRestarted { resumable: true },
            Queued,
            vec![],
        ),
        (
            Queued,
            E::DaemonRestarted { resumable: false },
            Queued,
            vec![],
        ),
    ];
    for status in LIVE {
        table.push((
            status,
            E::Exited { success: true },
            Done,
            vec![NotifyEnded(Done)],
        ));
        table.push((
            status,
            E::Exited { success: false },
            Failed,
            vec![NotifyEnded(Failed)],
        ));
        table.push((status, E::Cancel, Cancelling, vec![KillAgent]));
        table.push((
            status,
            E::DaemonRestarted { resumable: false },
            Orphaned,
            vec![NotifyEnded(Orphaned)],
        ));
    }
    for (from, event, to, effects) in table {
        let (next, got) = SessionMachine::advance(state(from, false), event).unwrap();
        assert_eq!((next.status, got), (to, effects), "{from:?} + {event:?}");
        assert!(!next.resumed);
    }
    for status in LIVE {
        let (next, got) =
            SessionMachine::advance(state(status, false), E::DaemonRestarted { resumable: true })
                .unwrap();
        assert_eq!((next, got), (state(Queued, true), vec![]));
    }
}

#[test]
fn final_statuses_reject_every_event_as_terminal() {
    for status in FINAL {
        for event in EVENTS {
            assert_eq!(
                SessionMachine::advance(state(status, false), event),
                Err(SessionReject::Terminal),
                "{status:?} + {event:?}"
            );
        }
    }
}

#[test]
fn unlisted_event_from_a_non_final_state_is_illegal() {
    let rejected = SessionMachine::advance(state(Queued, false), E::Started);
    assert_eq!(rejected, Err(SessionReject::Illegal));
    assert_eq!(SessionReject::Illegal.code(), SESSION_ILLEGAL_CODE);
    assert_eq!(SessionReject::Terminal.code(), SESSION_TERMINAL_CODE);
}

#[test]
fn second_resumable_restart_orphans() {
    let result =
        SessionMachine::advance(state(Running, true), E::DaemonRestarted { resumable: true });
    assert_eq!(
        result,
        Ok((state(Orphaned, true), vec![NotifyEnded(Orphaned)]))
    );
}

#[test]
fn cancelling_is_live_and_not_final_and_rejects_other_events() {
    assert!(Cancelling.is_live() && !Cancelling.is_final());
    assert!(Starting.is_live() && Running.is_live() && WaitingUser.is_live() && Idle.is_live());
    for status in [Queued, Done, Failed, Cancelled, Orphaned] {
        assert!(!status.is_live(), "{status:?}");
    }
    for event in [E::Launch, E::Started, E::QuestionAsked, E::QuestionAnswered] {
        assert_eq!(
            SessionMachine::advance(state(Cancelling, false), event),
            Err(SessionReject::Illegal),
            "{event:?}"
        );
    }
}

#[test]
fn a_completed_turn_clears_the_resumed_guard_of_a_running_session() {
    for status in [Running, WaitingUser, Idle] {
        assert_eq!(
            SessionMachine::advance(state(status, true), E::TurnCompleted),
            Ok((state(status, false), vec![])),
            "{status:?}"
        );
    }
    for status in [Queued, Starting, Cancelling] {
        assert_eq!(
            SessionMachine::advance(state(status, true), E::TurnCompleted),
            Err(SessionReject::Illegal),
            "{status:?}"
        );
    }
}

#[test]
fn a_session_whose_guard_was_cleared_resumes_again() {
    let (cleared, _) = SessionMachine::advance(state(Running, true), E::TurnCompleted).unwrap();
    assert_eq!(
        SessionMachine::advance(cleared, E::DaemonRestarted { resumable: true }),
        Ok((state(Queued, true), vec![]))
    );
}
