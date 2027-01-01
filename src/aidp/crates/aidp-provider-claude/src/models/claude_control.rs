use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use crate::models::child_cell::ChildCell;
use crate::models::permission_cell::PermissionCell;
use crate::models::question_cell::QuestionCell;
use crate::models::stdin_cell::StdinCell;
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
