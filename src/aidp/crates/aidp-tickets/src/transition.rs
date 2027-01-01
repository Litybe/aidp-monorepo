//! The manual status transition shared by the CLI and the gateway.

use crate::ledger;
use crate::model::{self, Actor, Status};
use crate::models::event::Event;
use crate::store::TicketStore;

/// Guards, applies and journals one status transition; returns the status the ticket left.
/// A refusal leaves the ticket and the journal untouched.
pub fn transition(
    store: &TicketStore,
    key: &str,
    to: Status,
    reason: Option<String>,
    actor: Actor,
    force: bool,
) -> anyhow::Result<Status> {
    let from = store.update(key, |ticket, _, _| {
        let from = ticket.status;
        model::guard(from, to, actor, force)?;
        ticket.status = to;
        Ok(from)
    })?;
    ledger::append(
        store.vault_root(),
        &Event::new(key, Some(from), to, actor).with_reason(reason),
    );
    Ok(from)
}
