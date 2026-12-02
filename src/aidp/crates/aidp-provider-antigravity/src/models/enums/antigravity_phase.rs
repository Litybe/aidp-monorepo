/// Where a Antigravity session is between its one-prompt processes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum AntigravityPhase {
    /// Started, no process yet: the first prompt has not arrived.
    #[default]
    Waiting,
    /// A process answers a message.
    Running,
    /// The last process ended well: the session waits for the next message.
    Idle,
    /// The session is over: an exit was reported.
    Ended,
}
