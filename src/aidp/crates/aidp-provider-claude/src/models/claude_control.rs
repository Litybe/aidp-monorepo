use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use crate::claude_provider::{ChildCell, PermissionCell, QuestionCell, StdinCell};
use aidp_provider_stdio::ExitSignal;

/// Cancels, answers permissions and questions for, and awaits one running Claude child.
#[derive(Clone)]
pub struct ClaudeControl {
    pub child: ChildCell,
    pub stdin: StdinCell,
    pub cancelled: Arc<AtomicBool>,
    pub exit: Arc<ExitSignal>,
    pub permissions: PermissionCell,
    pub questions: QuestionCell,
}
