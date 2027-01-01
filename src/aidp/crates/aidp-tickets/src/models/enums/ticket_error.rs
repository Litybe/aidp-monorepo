/// Why a read of the ticket store or of a state document failed.
#[derive(Debug, thiserror::Error)]
pub enum TicketError {
    #[error("{what} failed")]
    Read {
        what: String,
        #[source]
        source: anyhow::Error,
    },
}
