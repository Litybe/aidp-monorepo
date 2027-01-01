//! Bus event types the session layer emits and the gateway listens to, and the origin it compares.

pub const SESSION_ANSWERED_EVENT: &str = "session.answered";
pub const SESSION_DEQUEUED_EVENT: &str = "session.dequeued";
pub const SESSION_QUESTION_EVENT: &str = "session.question";
pub const WORKTREE_REMOVE_FAILED_EVENT: &str = "worktree.remove_failed";
/// Origin kind of the sessions the dispatcher launches.
pub const DISPATCHER_ORIGIN_KIND: &str = "dispatcher";
