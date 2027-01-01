//! Parent, sub-tasks and blockers of a ticket in the ticket routes, and `PUT /api/tickets/:key/links`.

use crate::models::ticket_view::TicketView;
use aidp_tickets::links;
use aidp_tickets::model::Ticket;
use aidp_tickets::models::ticket_links::TicketLinks;
use aidp_tickets::store::{or_warn, TicketStore};
use serde_json::{json, Value};

/// Sets `blockedBy` (key and state of each blocker) on the views of `tickets`.
pub fn attach_list(store: &TicketStore, tickets: &[Ticket], views: &mut [TicketView<'_>]) {
    let statuses = or_warn(store.statuses_of(&links::blocker_keys(tickets)));
    for (ticket, view) in tickets.iter().zip(views) {
        view.blocked_by = links::blockers_of(ticket, &statuses);
    }
}

/// [`attach_list`] for one ticket, plus its sub-tasks (`children`).
pub fn attach_one(store: &TicketStore, view: &mut TicketView<'_>) {
    let ticket = view.ticket;
    let statuses = or_warn(store.statuses_of(&links::blocker_keys(std::slice::from_ref(ticket))));
    view.blocked_by = links::blockers_of(ticket, &statuses);
    view.children = Some(or_warn(store.children_of(&ticket.key)));
}

/// `PUT /api/tickets/:key/links`: replaces the local links, answers the ticket view.
pub fn put(store: &TicketStore, key: &str, request: TicketLinks) -> anyhow::Result<Value> {
    let ticket = links::set(store, key, request)?;
    let mut view = crate::ticket_sync::ticket_view(&ticket);
    attach_one(store, &mut view);
    Ok(json!({ "ticket": view }))
}
