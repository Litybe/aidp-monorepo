use std::path::Path;
use std::sync::Mutex;

/// What a plan stage needs to run its tasks in isolated worktrees.
pub struct IsolationSetup<'a> {
    pub root: &'a Path,
    pub ticket_lock: &'a Mutex<()>,
}
