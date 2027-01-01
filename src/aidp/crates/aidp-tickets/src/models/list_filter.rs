use crate::model::{Source, Status};

/// Filter for `TicketStore::list`; every set field is pushed into the SQL query.
#[derive(Debug, Clone, Default)]
pub struct ListFilter {
    /// Empty means "any status".
    pub status: Vec<Status>,
    pub service: Option<String>,
    pub source: Option<Source>,
    /// Include archived tickets too. Default `false`.
    pub archived: bool,
    /// Only tickets written after this instant, in milliseconds.
    pub updated_since_ms: Option<i64>,
}
