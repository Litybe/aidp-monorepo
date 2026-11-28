use super::*;
use StageMachineEffect::{RecordUsage, RunAgain};
use StageMachineEvent as E;

type Row = (
    NativeStageMachineState,
    StageMachineEvent,
    NativeStageMachineState,
    Vec<StageMachineEffect>,
);

fn at(status: NativeStageStatus, resumed: bool) -> NativeStageMachineState {
    NativeStageMachineState { status, resumed }
}

fn table() -> Vec<Row> {
    let mut rows: Vec<Row> = Vec::new();
    for resumed in [false, true] {
        for from in [Pending, Running] {
            rows.push((at(from, resumed), E::Began, at(Running, resumed), vec![]));
        }
        rows.push((
            at(Running, resumed),
            E::Settled,
            at(Done, resumed),
            vec![RecordUsage],
        ));
        for from in [Pending, Running, Done, Failed] {
            rows.push((at(from, resumed), E::Failed, at(Failed, resumed), vec![]));
        }
        rows.push((
            at(Running, resumed),
            E::Cancelled,
            at(Cancelled, resumed),
            vec![],
        ));
        for from in [Pending, Running, Failed, Cancelled] {
            rows.push((at(from, resumed), E::Skipped, at(Skipped, resumed), vec![]));
        }
        rows.push((
            at(Pending, resumed),
            E::Completed,
            at(Done, resumed),
            vec![],
        ));
        for from in NativeStageStatus::ALL {
            rows.push((at(from, resumed), E::Reset, at(Pending, resumed), vec![]));
        }
    }
    rows.push((
        at(Running, false),
        E::DaemonRestarted,
        at(Pending, true),
        vec![RunAgain],
    ));
    rows.push((
        at(Running, true),
        E::DaemonRestarted,
        at(Failed, true),
        vec![],
    ));
    rows
}

#[test]
fn every_listed_transition_matches_the_table() {
    for (from, event, to, effects) in table() {
        assert_eq!(
            NativeStageMachine::advance(from, event),
            Ok((to, effects)),
            "{from:?} {event:?}"
        );
    }
}

#[test]
fn every_other_move_is_refused() {
    let legal = table();
    for status in NativeStageStatus::ALL {
        for resumed in [false, true] {
            for event in StageMachineEvent::ALL {
                let from = at(status, resumed);
                if legal.iter().any(|row| row.0 == from && row.1 == event) {
                    continue;
                }
                assert_eq!(
                    NativeStageMachine::advance(from, event),
                    Err(StageMachineReject::Illegal),
                    "{from:?} {event:?}"
                );
            }
        }
    }
}

#[test]
fn a_settled_or_skipped_row_only_moves_back_by_reset() {
    for status in [Done, Skipped] {
        for event in StageMachineEvent::ALL {
            let moved = NativeStageMachine::advance(at(status, false), event).is_ok();
            let expected = event == E::Reset || (status == Done && event == E::Failed);
            assert_eq!(moved, expected, "{status:?} {event:?}");
        }
    }
}

#[test]
fn journal_codes_are_pinned() {
    let statuses: Vec<u8> = NativeStageStatus::ALL.iter().map(|s| s.code()).collect();
    assert_eq!(statuses, [1, 2, 3, 4, 5, 6]);
    let events: Vec<u8> = StageMachineEvent::ALL.iter().map(|e| e.code()).collect();
    assert_eq!(events, [1, 2, 3, 4, 5, 6, 7, 8]);
    for status in NativeStageStatus::ALL {
        assert_eq!(NativeStageStatus::from_code(status.code()), Some(status));
    }
    for event in StageMachineEvent::ALL {
        assert_eq!(StageMachineEvent::from_code(event.code()), Some(event));
    }
    assert_eq!(NativeStageStatus::from_code(7), None);
    assert_eq!(StageMachineEvent::from_code(0), None);
    assert_eq!(NativeStageStatus::Cancelled.code(), 6);
    assert_eq!(StageMachineEvent::DaemonRestarted.code(), 8);
    assert_eq!(
        StageMachineReject::Illegal.code(),
        "native_stage_event_illegal"
    );
}
