//! What one turn of a provider's stream has said so far.

/// The assistant text of the turn and the mark of the turn end already reported.
#[derive(Debug, Default)]
pub struct ReplyState {
    /// Chunks not yet shown as a text event.
    pub pending_text: String,
    /// The last text shown, the reply of a turn whose end names none.
    pub last_reply: String,
    /// True once the turn end was reported.
    pub result_seen: bool,
    /// True once the reported turn end was a failure.
    pub result_failed: bool,
}
