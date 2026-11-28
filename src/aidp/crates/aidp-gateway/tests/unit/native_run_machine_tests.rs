use super::*;
use crate::models::constants::native_reject::{NATIVE_RUN_ILLEGAL_CODE, NATIVE_RUN_TERMINAL_CODE};
use RunMachineEffect::RecordEnded;
use RunMachineEvent as E;

type Row = (
    NativeRunStatus,
    RunMachineEvent,
    NativeRunStatus,
    Vec<RunMachineEffect>,
);

fn table() -> Vec<Row> {
    let mut rows: Vec<Row> = Vec::new();
    for from in [Pending, Running, WaitingGate] {
        rows.push((from, E::Started, Running, vec![]));
    }
    rows.push((Paused, E::Resumed, Running, vec![]));
    for from in [Running, WaitingGate] {
        rows.push((from, E::GateReached, WaitingGate, vec![]));
    }
    for from in [Running, WaitingGate, Paused] {
        rows.push((from, E::GateApproved, Running, vec![]));
    }
    for from in [Running, WaitingGate, Paused] {
        rows.push((from, E::Halted, Paused, vec![]));
    }
    rows.push((Running, E::Finished, Done, vec![RecordEnded]));
    for from in [Pending, Running, WaitingGate, Paused] {
        rows.push((from, E::Failed, Failed, vec![RecordEnded]));
        rows.push((from, E::Cancelled, Cancelled, vec![RecordEnded]));
    }
    rows
}

#[test]
fn every_listed_transition_matches_the_table() {
    for (from, event, to, effects) in table() {
        assert_eq!(
            NativeRunMachine::advance(from, event),
            Ok((to, effects)),
            "{from:?} {event:?}"
        );
    }
}

#[test]
fn every_other_move_is_refused_by_kind() {
    let legal = table();
    for from in NativeRunStatus::ALL {
        for event in RunMachineEvent::ALL {
            if legal.iter().any(|row| row.0 == from && row.1 == event) {
                continue;
            }
            let expected = if from.is_terminal() {
                RunMachineReject::Terminal
            } else {
                RunMachineReject::Illegal
            };
            assert_eq!(
                NativeRunMachine::advance(from, event),
                Err(expected),
                "{from:?} {event:?}"
            );
        }
    }
}

#[test]
fn a_final_run_refuses_every_event() {
    for from in [Done, Failed, Cancelled] {
        for event in RunMachineEvent::ALL {
            assert_eq!(
                NativeRunMachine::advance(from, event),
                Err(RunMachineReject::Terminal)
            );
        }
    }
}

#[test]
fn reject_codes_are_stable() {
    assert_eq!(RunMachineReject::Terminal.code(), NATIVE_RUN_TERMINAL_CODE);
    assert_eq!(RunMachineReject::Illegal.code(), NATIVE_RUN_ILLEGAL_CODE);
    assert_eq!(NATIVE_RUN_TERMINAL_CODE, "native_run_terminal");
    assert_eq!(NATIVE_RUN_ILLEGAL_CODE, "native_run_event_illegal");
}

#[test]
fn journal_codes_are_pinned() {
    let statuses: Vec<u8> = NativeRunStatus::ALL.iter().map(|s| s.code()).collect();
    assert_eq!(statuses, [1, 2, 3, 4, 5, 6, 7]);
    let events: Vec<u8> = RunMachineEvent::ALL.iter().map(|e| e.code()).collect();
    assert_eq!(events, [1, 2, 3, 4, 5, 6, 7, 8]);
    for status in NativeRunStatus::ALL {
        assert_eq!(NativeRunStatus::from_code(status.code()), Some(status));
    }
    for event in RunMachineEvent::ALL {
        assert_eq!(RunMachineEvent::from_code(event.code()), Some(event));
    }
    assert_eq!(NativeRunStatus::from_code(0), None);
    assert_eq!(RunMachineEvent::from_code(9), None);
    assert_eq!(NativeRunStatus::Paused.code(), 4);
    assert_eq!(RunMachineEvent::Halted.code(), 5);
}
