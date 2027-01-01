use aidp_provider_stdio::models::reply_state::ReplyState;

/// Turns the events of one Antigravity process into neutral agent events.
#[derive(Debug, Default)]
pub struct AntigravityTranslator {
    pub(crate) reply: ReplyState,
    /// Index of the `agent_response` step whose text is pending.
    pub(crate) text_step: Option<u64>,
    /// Indexes of the tool steps whose call was already reported.
    pub(crate) tools_started: Vec<u64>,
}
