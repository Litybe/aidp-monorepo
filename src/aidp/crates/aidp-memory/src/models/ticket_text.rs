/// The text of a ticket that retrieval should find.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TicketText {
    pub key: String,
    pub summary: String,
    pub body: String,
}
