use crate::models::constants::model_service::TRIGGER_EMBED_PENDING;
use crate::models::constants::ticket_text::TRIGGER_TICKET_TEXT;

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
            Self::EmbedPending => TRIGGER_EMBED_PENDING,
            Self::TicketText => TRIGGER_TICKET_TEXT,
        }
    }
}
