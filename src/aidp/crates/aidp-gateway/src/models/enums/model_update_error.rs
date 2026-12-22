/// Failure returned when handling a decision on a model update proposal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModelUpdateError {
    NotFound,
    AlreadyRunning,
    AlreadyDecided,
    InvalidMap,
    Unavailable(String),
    Io(String),
}
