use crate::models::enums::SessionStatus;

/// What the runner must do after a session transition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionEffect {
    SpawnAgent,
    KillAgent,
    NotifyEnded(SessionStatus),
}
