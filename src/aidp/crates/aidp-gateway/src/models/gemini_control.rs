use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use super::exit_signal::ExitSignal;
use crate::claude_provider::ChildCell;

/// Cancels and awaits one running Gemini child.
pub(crate) struct GeminiControl {
    pub(crate) child: ChildCell,
    pub(crate) cancelled: Arc<AtomicBool>,
    pub(crate) exit: Arc<ExitSignal>,
}
