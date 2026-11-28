use super::enums::GeminiPhase;

/// What the control and the pump of one Gemini session share, behind one lock.
#[derive(Debug, Default)]
pub struct GeminiTurnState {
    pub phase: GeminiPhase,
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
