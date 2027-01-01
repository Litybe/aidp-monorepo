use crate::models::PrStatusSource;
use crate::prs::{handle_ticket_pr, PrStatusCache};
use aidp_gateway_base::models::ticket_locator::TicketLocator;
use aidp_integrations::pr::PrStatus;
use std::sync::Arc;

/// A source that reads through the daemon's PR status cache.
pub struct CachedPrStatusSource {
    cache: Arc<PrStatusCache>,
    locate: TicketLocator,
}

impl CachedPrStatusSource {
    pub fn new(cache: Arc<PrStatusCache>, locate: TicketLocator) -> Self {
        CachedPrStatusSource { cache, locate }
    }
}

impl PrStatusSource for CachedPrStatusSource {
    fn refresh(&self, key: &str) -> Option<PrStatus> {
        let (ticket, project_dir) = (self.locate)(key)?;
        handle_ticket_pr(&self.cache, &ticket, &ticket.key, &project_dir, true).ok()
    }

    fn status(&self, key: &str) -> Option<PrStatus> {
        let (ticket, project_dir) = (self.locate)(key)?;
        handle_ticket_pr(&self.cache, &ticket, &ticket.key, &project_dir, false).ok()
    }
}
