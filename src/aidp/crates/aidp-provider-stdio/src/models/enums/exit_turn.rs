/// The turn end an exited process still owes.
#[derive(Debug)]
pub enum ExitTurn {
    /// A successful turn with this reply.
    Reply(String),
    /// A failed turn with this message.
    Failed(String),
}
