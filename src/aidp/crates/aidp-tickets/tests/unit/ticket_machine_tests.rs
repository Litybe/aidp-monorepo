use super::*;
use crate::model::Actor;
use crate::models::enums::adoption_reason::AdoptionReason;

const ALL_STATUSES: [Status; 7] = [
    Status::Todo,
    Status::Queued,
    Status::InProgress,
    Status::InReview,
    Status::Done,
    Status::Blocked,
    Status::Cancelled,
];
const ALL_ACTORS: [Actor; 5] = [
    Actor::Cli,
    Actor::Dispatcher,
    Actor::Sync,
    Actor::Human,
    Actor::Flow,
];

fn request(to: Status, actor: Actor, force: bool, reason: Option<AdoptionReason>) -> TicketMove {
    TicketMove {
        to,
        actor,
        force,
        reason,
    }
}

#[test]
fn the_machine_agrees_with_the_guard_for_every_status_pair_actor_and_force() {
    for from in ALL_STATUSES {
        for to in ALL_STATUSES {
            for actor in ALL_ACTORS {
                for force in [false, true] {
                    let guarded = guard_with_reason(from, to, actor, force, None);
                    let moved = TicketMachine::advance(from, request(to, actor, force, None));
                    match (guarded, moved) {
                        (Ok(()), Ok((landed, effects))) => {
                            assert_eq!(landed, to);
                            assert!(effects.is_empty());
                        }
                        (Err(refusal), Err(rejected)) => {
                            assert_eq!(refusal.to_string(), rejected.to_string());
                        }
                        (guarded, moved) => {
                            panic!("{from} -> {to} by {actor}: {guarded:?} vs {moved:?}")
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn the_machine_accepts_an_adoption_shortcut_only_with_its_reason() {
    let adopt = request(
        Status::InReview,
        Actor::Human,
        false,
        Some(AdoptionReason::Adopt),
    );
    assert_eq!(
        TicketMachine::advance(Status::Todo, adopt).unwrap().0,
        Status::InReview
    );
    let bare = request(Status::InReview, Actor::Human, false, None);
    assert!(TicketMachine::advance(Status::Todo, bare).is_err());
}
