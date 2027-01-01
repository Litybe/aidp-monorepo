use crate::sessions::SessionManager;
use aidp_gateway_base::models::session_query::SessionQuery;
use aidp_gateway_base::models::session_record::SessionRecord;

/// A re-readable, paged view of the sessions matching a query: each pass over `&stream` reads
/// the database one page at a time and holds no more than that page.
pub struct SessionStream<'a> {
    pub manager: &'a SessionManager,
    pub query: SessionQuery,
}

impl<'a, 'b> IntoIterator for &'b SessionStream<'a> {
    type Item = SessionRecord;
    type IntoIter = Box<dyn Iterator<Item = SessionRecord> + 'b>;

    fn into_iter(self) -> Self::IntoIter {
        self.manager.paged(&self.query)
    }
}
