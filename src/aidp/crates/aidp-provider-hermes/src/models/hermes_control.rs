use std::sync::Arc;

use super::hermes_session::HermesSession;

/// The controls of one Hermes session: messages, interrupt, close, cancel and wait.
pub struct HermesControl {
    pub(crate) session: Arc<HermesSession>,
}
