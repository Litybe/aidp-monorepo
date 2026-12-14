//! Parent, sub-tasks and blockers of a ticket in the ticket routes, and `PUT /api/tickets/:key/links`.

use aidp_tickets::links;
use aidp_tickets::model::Ticket;
use aidp_tickets::models::ticket_links::TicketLinks;
use aidp_tickets::store::{ListFilter, TicketStore};
use serde_json::{json, Value};

const PARENT_FIELD: &str = "parent";
const BLOCKED_BY_FIELD: &str = "blockedBy";
const CHILDREN_FIELD: &str = "children";
const LINKS_FIELD: &str = "links";

/// Adds `parent` and `blockedBy` (key and state of each blocker) to the views of `tickets`.
pub fn attach_list(store: &TicketStore, tickets: &[Ticket], views: &mut Value) {
    let statuses = store.statuses_of(&links::blocker_keys(tickets));
    let Some(views) = views.as_array_mut() else {
        return;
    };
    for (ticket, view) in tickets.iter().zip(views.iter_mut()) {
        insert_links(ticket, view, &statuses);
    }
}

/// [`attach_list`] for one ticket, plus its sub-tasks (`children`).
pub fn attach_one(store: &TicketStore, ticket: &Ticket, view: &mut Value) {
    let statuses = store.statuses_of(&links::blocker_keys(std::slice::from_ref(ticket)));
    insert_links(ticket, view, &statuses);
    let children = links::children_of(&ticket.key, &store.list(&ListFilter::default()));
    view[CHILDREN_FIELD] = json!(children);
}

fn insert_links(
    ticket: &Ticket,
    view: &mut Value,
    statuses: &std::collections::HashMap<String, aidp_tickets::model::Status>,
) {
    view[PARENT_FIELD] = json!(links::parent_of(ticket));
    view[BLOCKED_BY_FIELD] = json!(links::blockers_of(ticket, statuses));
    view[LINKS_FIELD] = json!(ticket.autopilot.links);
}

/// `PUT /api/tickets/:key/links`: replaces the local links, answers the ticket view.
pub fn put(store: &TicketStore, key: &str, request: TicketLinks) -> anyhow::Result<Value> {
    let ticket = links::set(store, key, request)?;
    let mut view = crate::ticket_sync::ticket_view(&ticket);
    attach_one(store, &ticket, &mut view);
    Ok(json!({ "ticket": view }))
}
