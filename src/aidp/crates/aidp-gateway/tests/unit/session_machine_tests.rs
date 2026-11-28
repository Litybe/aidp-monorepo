use super::*;
use SessionEffect::{KillAgent, NotifyEnded, SpawnAgent};
use SessionEvent as E;

const FINAL: [SessionStatus; 4] = [Done, Failed, Cancelled, Orphaned];
const LIVE: [SessionStatus; 4] = [Starting, Running, WaitingUser, RateLimited];
const EVENTS: [SessionEvent; 10] = [
    E::Launch,
    E::Started,
    E::QuestionAsked,
    E::QuestionAnswered,
    E::RateLimited,
    E::RateLimitCleared,
    E::Exited { success: true },
    E::Cancel,
    E::DaemonRestarted { resumable: true },
    E::DaemonRestarted { resumable: false },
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
        (Running, E::RateLimited, RateLimited, vec![]),
        (RateLimited, E::RateLimited, RateLimited, vec![]),
        (RateLimited, E::RateLimitCleared, Running, vec![]),
        (Queued, E::Cancel, Cancelled, vec![NotifyEnded(Cancelled)]),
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
        table.push((
            status,
            E::Cancel,
            Cancelled,
            vec![KillAgent, NotifyEnded(Cancelled)],
        ));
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
