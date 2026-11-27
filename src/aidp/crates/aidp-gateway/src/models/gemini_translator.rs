/// Turns the events of one Gemini run into the stream-json lines the session pipeline reads.
#[derive(Debug, Default)]
pub struct GeminiTranslator {
    pub(crate) pending_text: String,
    pub(crate) last_reply: String,
    pub(crate) result_failed: bool,
}
