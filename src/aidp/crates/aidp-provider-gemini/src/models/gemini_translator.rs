use aidp_provider_stdio::models::reply_state::ReplyState;

/// Turns the events of one Gemini process into neutral agent events.
#[derive(Debug, Default)]
pub struct GeminiTranslator {
    pub(crate) reply: ReplyState,
    /// The last `error` event of severity error, when one came.
    pub(crate) last_error: Option<String>,
    /// The assistant wrote text or ran a tool.
    pub(crate) worked: bool,
}
