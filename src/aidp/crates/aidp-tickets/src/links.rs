//! Local parent and blocker links of tickets: the blockers the dispatcher honours, the sub-tasks
//! of a ticket and the checks on a new set of links.

use std::collections::{BTreeMap, HashMap};

use crate::blockers;
use crate::model::{Status, Ticket};
use crate::models::blocker_link::BlockerLink;
use crate::models::constants::github::DEFAULT_KEY_PREFIX;
use crate::models::enums::issue_state::IssueState;
use crate::models::enums::{links_error::LinksError, ticket_error::TicketError};
use crate::models::list_filter::ListFilter;
use crate::models::ticket_child::TicketChild;
use crate::models::ticket_links::TicketLinks;
use crate::state_access::read_failed;
use crate::store::TicketStore;
use crate::ticket_rows;

/// A local blocker stops blocking once its ticket is done or cancelled.
fn state_of(status: Status) -> IssueState {
    if status.is_finished() {
        IssueState::Closed
    } else {
        IssueState::Open
    }
}

/// Every blocker of `ticket`: the GitHub ones, then the local ones found in `statuses`.
/// A local blocker no ticket carries any more is dropped.
pub fn blockers_of(ticket: &Ticket, statuses: &HashMap<String, Status>) -> Vec<BlockerLink> {
    let mut found: Vec<BlockerLink> = ticket
        .github
        .as_ref()
        .map(|github| github.blocked_by.clone())
        .unwrap_or_default();
    for key in &ticket.autopilot.links.blocked_by {
        if found.iter().any(|link| &link.key == key) {
            continue;
        }
        if let Some(status) = statuses.get(key) {
            found.push(BlockerLink {
                key: key.clone(),
                state: state_of(*status),
            });
        }
    }
    found
}

/// The local blocker keys of `tickets`, once each: the keys whose status the planner needs.
pub fn blocker_keys(tickets: &[Ticket]) -> Vec<String> {
    let mut keys: Vec<String> = tickets
        .iter()
        .flat_map(|ticket| ticket.autopilot.links.blocked_by.iter().cloned())
        .collect();
    keys.sort();
    keys.dedup();
    keys
}

/// The parent key: the local link, else the parent issue of a mirrored bug ticket.
pub fn parent_of(ticket: &Ticket) -> Option<String> {
    ticket.autopilot.links.parent.clone().or_else(|| {
        ticket
            .github
            .as_ref()
            .and_then(|github| github.parent)
            .map(|number| {
                let prefix = ticket.key.rsplit_once('-').map(|(prefix, _)| prefix);
                format!("{}-{number}", prefix.unwrap_or(DEFAULT_KEY_PREFIX))
            })
    })
}

/// The sub-tasks of `key` among `tickets`.
pub fn children_of(key: &str, tickets: &[Ticket]) -> Vec<TicketChild> {
    tickets
        .iter()
        .filter(|ticket| parent_of(ticket).as_deref() == Some(key))
        .map(|ticket| TicketChild {
            key: ticket.key.clone(),
            summary: ticket.summary.clone(),
            status: ticket.status,
        })
        .collect()
}

impl TicketStore {
    /// The sub-tasks of `key`, archived ones left out; only the rows naming it are decoded.
    pub fn children_of(&self, key: &str) -> Result<Vec<TicketChild>, TicketError> {
        let candidates = self
            .database()
            .read(|connection| ticket_rows::child_candidates(connection, key))
            .map_err(read_failed("listing sub-tasks"))?;
        Ok(children_of(key, &candidates))
    }
}

/// Refuses `links` for `key` when a target is the ticket itself, is unknown, or closes a cycle
/// of blockers or of parents.
pub fn check(key: &str, links: &TicketLinks, tickets: &[Ticket]) -> Result<(), LinksError> {
    for target in links.parent.iter().chain(links.blocked_by.iter()) {
        if target == key {
            return Err(LinksError::SelfLink);
        }
        if !tickets.iter().any(|ticket| &ticket.key == target) {
            return Err(LinksError::UnknownTicket(target.clone()));
        }
    }
    let mut graph: BTreeMap<String, Vec<String>> = tickets
        .iter()
        .map(|ticket| {
            let mut blockers = ticket.autopilot.links.blocked_by.clone();
            if let Some(github) = &ticket.github {
                blockers.extend(github.blocked_by.iter().map(|link| link.key.clone()));
            }
            (ticket.key.clone(), blockers)
        })
        .collect();
    graph.insert(key.to_string(), links.blocked_by.clone());
    if blockers::in_cycle(key, &graph) {
        return Err(LinksError::Cycle);
    }
    let mut current = links.parent.clone();
    for _ in 0..=tickets.len() {
        let Some(parent) = current else {
            return Ok(());
        };
        if parent == key {
            return Err(LinksError::Cycle);
        }
        current = tickets
            .iter()
            .find(|ticket| ticket.key == parent)
            .and_then(parent_of);
    }
    Err(LinksError::Cycle)
}

/// Replaces the local links of `key` after [`check`]; returns the stored ticket.
pub fn set(store: &TicketStore, key: &str, mut links: TicketLinks) -> anyhow::Result<Ticket> {
    let mut seen = Vec::new();
    links.blocked_by.retain(|blocker| {
        let fresh = !seen.contains(blocker);
        seen.push(blocker.clone());
        fresh
    });
    let (ticket, ()) = store.update_in_transaction(key, |connection, ticket, _body, _extra| {
        let tickets = crate::ticket_rows::query(connection, &ListFilter::default(), false)?;
        check(key, &links, &tickets)?;
        ticket.autopilot.links = links;
        Ok(())
    })?;
    Ok(ticket)
}

#[cfg(test)]
#[path = "../tests/unit/links_tests.rs"]
mod tests;
