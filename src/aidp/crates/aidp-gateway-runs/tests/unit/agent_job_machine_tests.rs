use super::*;
use crate::models::constants::native_reject::{AGENT_JOB_ILLEGAL_CODE, AGENT_JOB_TERMINAL_CODE};
use AgentJobEffect::Fail;
use AgentJobEvent as E;

type Row = (
    AgentJobMachineState,
    AgentJobEvent,
    AgentJobMachineState,
    Vec<AgentJobEffect>,
);

fn at(phase: AgentJobPhase, claims: u32, resumed: bool) -> AgentJobMachineState {
    AgentJobMachineState {
        phase,
        claims,
        resumed,
    }
}

fn table() -> Vec<Row> {
    let mut rows: Vec<Row> = Vec::new();
    for claims in 0..=MAX_CLAIMS {
        for resumed in [false, true] {
            rows.push((
                at(Pending, claims, resumed),
                E::Claimed,
                at(Claimed, claims + 1, resumed),
                vec![],
            ));
            rows.push((
                at(Pending, claims, resumed),
                E::NoHost,
                at(Done, claims, resumed),
                vec![Fail(REASON_NO_HOST)],
            ));
            rows.push((
                at(Claimed, claims, resumed),
                E::HostTimedOut,
                at(Done, claims, resumed),
                vec![Fail(REASON_HOST_TIMEOUT)],
            ));
            rows.push((
                at(Claimed, claims, resumed),
                E::Delivered,
                at(Done, claims, resumed),
                vec![],
            ));
            for from in [Pending, Claimed] {
                rows.push((
                    at(from, claims, resumed),
                    E::CancelRequested,
                    at(Cancelled, claims, resumed),
                    vec![],
                ));
            }
            for from in [Done, Consumed] {
                rows.push((
                    at(from, claims, resumed),
                    E::Consumed,
                    at(Consumed, claims, resumed),
                    vec![],
                ));
            }
            let expired = if claims >= MAX_CLAIMS {
                (
                    at(Done, claims, resumed),
                    vec![Fail(REASON_INTERRUPTED_TWICE)],
                )
            } else {
                (at(Pending, claims, true), vec![])
            };
            rows.push((
                at(Claimed, claims, resumed),
                E::LeaseExpired,
                expired.0,
                expired.1,
            ));
        }
    }
    rows
}

#[test]
fn every_listed_transition_matches_the_table() {
    for (from, event, to, effects) in table() {
        assert_eq!(
            AgentJobMachine::advance(from, event),
            Ok((to, effects)),
            "{from:?} {event:?}"
        );
    }
}

#[test]
fn every_other_move_is_refused_by_kind() {
    let legal = table();
    for phase in AgentJobPhase::ALL {
        for claims in 0..=MAX_CLAIMS {
            for resumed in [false, true] {
                for event in AgentJobEvent::ALL {
                    let from = at(phase, claims, resumed);
                    if legal.iter().any(|row| row.0 == from && row.1 == event) {
                        continue;
                    }
                    let expected = if phase.is_terminal() {
                        AgentJobReject::Terminal
                    } else {
                        AgentJobReject::Illegal
                    };
                    assert_eq!(
                        AgentJobMachine::advance(from, event),
                        Err(expected),
                        "{from:?} {event:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn an_open_job_ends_only_by_failure_delivery_or_cancel() {
    for phase in [Pending, Claimed] {
        for event in AgentJobEvent::ALL {
            let moved = AgentJobMachine::advance(at(phase, 1, false), event)
                .is_ok_and(|(next, _)| matches!(next.phase, Done | Cancelled));
            let expected = matches!(
                (phase, event),
                (Pending, E::NoHost)
                    | (Claimed, E::HostTimedOut | E::Delivered)
                    | (_, E::CancelRequested)
            );
            assert_eq!(moved, expected, "{phase:?} {event:?}");
        }
    }
}

#[test]
fn refusal_codes_are_pinned() {
    assert_eq!(AgentJobReject::Terminal.code(), AGENT_JOB_TERMINAL_CODE);
    assert_eq!(AgentJobReject::Illegal.code(), AGENT_JOB_ILLEGAL_CODE);
    assert_eq!(AGENT_JOB_TERMINAL_CODE, "agent_job_terminal");
    assert_eq!(AGENT_JOB_ILLEGAL_CODE, "agent_job_event_illegal");
}
