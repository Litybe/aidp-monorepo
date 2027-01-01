/// Why a re-index runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReindexTrigger {
    Api,
    Merge,
    Run,
    CatchUp,
    EmbedPending,
    TicketText,
}

impl ReindexTrigger {
    /// The spelling published with the outcome.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Api => "api",
            Self::Merge => "merge",
            Self::Run => "run",
            Self::CatchUp => "catch-up",
            Self::EmbedPending => "embed-pending",
            Self::TicketText => "ticket-text",
        }
    }
}
