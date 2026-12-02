use super::enums::AntigravityPhase;

/// What the control and the pump of one Antigravity session share, behind one lock.
#[derive(Debug, Default)]
pub struct AntigravityTurnState {
    pub phase: AntigravityPhase,
    /// The first message was sent: later ones resume the provider session.
    pub prompted: bool,
    pub provider_session_id: Option<String>,
    pub cancelled: bool,
    pub interrupted: bool,
    /// The input was closed: the session ends when the running process does.
    pub closing: bool,
    /// The running process already reported its turn end.
    pub turn_reported: bool,
}
