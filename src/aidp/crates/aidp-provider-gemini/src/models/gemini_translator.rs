/// Turns the events of one Gemini process into neutral agent events.
#[derive(Debug, Default)]
pub struct GeminiTranslator {
    pub(crate) pending_text: String,
    pub(crate) last_reply: String,
    pub(crate) result_seen: bool,
    pub(crate) result_failed: bool,
    /// The last `error` event of severity error, when one came.
    pub(crate) last_error: Option<String>,
    /// The assistant wrote text or ran a tool.
    pub(crate) worked: bool,
}

impl GeminiTranslator {
    /// True once a failed turn was reported, by the CLI or by its exit.
    pub fn failed(&self) -> bool {
        self.result_failed
    }
}
