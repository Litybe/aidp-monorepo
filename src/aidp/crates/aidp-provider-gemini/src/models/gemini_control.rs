use std::sync::Arc;

use super::gemini_session::GeminiSession;

/// The controls of one Gemini session: messages, interrupt, close, cancel and wait.
pub struct GeminiControl {
    pub(crate) session: Arc<GeminiSession>,
}
