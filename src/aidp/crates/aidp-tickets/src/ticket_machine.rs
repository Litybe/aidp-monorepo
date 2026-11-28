//! The ticket status machine: the matrix and actor rules of [`guard_with_reason`] behind the
//! [`Machine`] contract. A move that passes lands on its target and asks nothing.

use crate::model::{guard_with_reason, Status};
use crate::models::ticket_move::TicketMove;
use aidp_fsm::{Machine, Transition};
use std::convert::Infallible;

/// The ticket machine; see [`Machine`].
pub struct TicketMachine;

impl Machine for TicketMachine {
    type State = Status;
    type Event = TicketMove;
    type Effect = Infallible;
    type Reject = anyhow::Error;

    fn advance(state: Status, event: TicketMove) -> Transition<Self> {
        guard_with_reason(state, event.to, event.actor, event.force, event.reason)?;
        Ok((event.to, Vec::new()))
    }
}

#[cfg(test)]
#[path = "../tests/unit/ticket_machine_tests.rs"]
mod tests;
