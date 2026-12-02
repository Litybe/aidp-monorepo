use std::sync::Arc;

use super::antigravity_session::AntigravitySession;

/// The controls of one Antigravity session: messages, interrupt, close, cancel and wait.
pub struct AntigravityControl {
    pub(crate) session: Arc<AntigravitySession>,
}
