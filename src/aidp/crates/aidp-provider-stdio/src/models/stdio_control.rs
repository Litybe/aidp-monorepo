use std::sync::Arc;

use super::stdio_session::StdioSession;

/// The controls of one session: messages, interrupt, close, cancel and wait.
pub struct StdioControl<D> {
    pub(crate) session: Arc<StdioSession<D>>,
}
