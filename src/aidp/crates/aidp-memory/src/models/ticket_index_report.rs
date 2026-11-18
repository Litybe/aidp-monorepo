/// What one indexing of ticket texts did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TicketIndexReport {
    /// Tickets chunked for the first time.
    pub indexed: usize,
    /// Tickets whose text changed and were chunked again.
    pub updated: usize,
    /// Tickets whose text was already indexed.
    pub unchanged: usize,
    /// Chunks of the old file-based ticket index dropped.
    pub legacy_removed: usize,
    /// Chunks embedded.
    pub embedded: usize,
}
