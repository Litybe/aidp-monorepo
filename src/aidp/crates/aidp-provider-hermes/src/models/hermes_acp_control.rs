use std::sync::Arc;

use super::hermes_acp_session::HermesAcpSession;

/// The controls of one ACP session: messages, interrupt, close, cancel and wait.
pub struct HermesAcpControl {
    pub(crate) session: Arc<HermesAcpSession>,
}
