use std::sync::Arc;

use super::hermes_acp_session::HermesAcpSession;

/// Ends the session as failed when the pump thread unwinds before it finished the session itself.
pub struct HermesAcpPumpGuard {
    pub session: Arc<HermesAcpSession>,
    pub armed: bool,
}

impl Drop for HermesAcpPumpGuard {
    fn drop(&mut self) {
        if self.armed {
            self.session.finish(None, true);
        }
    }
}
