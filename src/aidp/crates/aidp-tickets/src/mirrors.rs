//! The GitHub mirrors of the store, shared by the sync and the bug tickets.

use crate::model::{Source, Ticket};
use crate::models::enums::ticket_error::TicketError;
use crate::models::github_meta::GithubMeta;
use crate::models::list_filter::ListFilter;
use crate::store::TicketStore;

/// The mirrors of every repository, those written after `since_ms` only when it is given.
pub(crate) fn github_mirrors(
    store: &TicketStore,
    since_ms: Option<i64>,
) -> Result<Vec<Ticket>, TicketError> {
    store.list(&ListFilter {
        source: Some(Source::Github),
        updated_since_ms: since_ms,
        ..ListFilter::default()
    })
}

/// The GitHub coordinates of a mirror, refused for a local ticket.
pub(crate) fn github_of(store: &TicketStore, key: &str) -> anyhow::Result<(Ticket, GithubMeta)> {
    let (ticket, _, _) = store.get(key)?;
    let meta = ticket.github.clone().ok_or_else(|| {
        aidp_core::domain_error::DomainError::Conflict(format!(
            "`{key}` is not a GitHub mirror (source: {})",
            ticket.source
        ))
    })?;
    Ok((ticket, meta))
}
