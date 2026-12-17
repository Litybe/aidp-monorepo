//! Why a Hermes cron pause or resume was refused or failed.

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HermesCronError {
    InvalidId,
    NotFound,
    Unavailable(String),
    TimedOut,
    Failed(String),
}
