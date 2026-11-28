use crate::models::constants::session_reject::{
    SESSION_ILLEGAL_CODE, SESSION_NOT_SAVED_CODE, SESSION_TERMINAL_CODE,
};

/// Why the session machine refused an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionReject {
    /// The session is already in a final status.
    Terminal,
    /// The event is not allowed from this non-final status.
    Illegal,
    /// The move was legal but its database write failed, so nothing changed.
    NotSaved,
}

impl SessionReject {
    /// The stable machine code of the refusal.
    pub const fn code(self) -> &'static str {
        match self {
            SessionReject::Terminal => SESSION_TERMINAL_CODE,
            SessionReject::Illegal => SESSION_ILLEGAL_CODE,
            SessionReject::NotSaved => SESSION_NOT_SAVED_CODE,
        }
    }
}
