/// Why a background pass of the GitHub ticket source did nothing.
#[derive(Debug, thiserror::Error)]
pub enum TicketSyncError {
    #[error("cannot open the ticket store: {0:#}")]
    Open(anyhow::Error),
    #[error("{0:#}")]
    Sync(anyhow::Error),
}
