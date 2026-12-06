/// Turns the events of one Hermes process into neutral agent events.
#[derive(Debug, Default)]
pub struct HermesTranslator {
    pub(crate) pending_text: String,
    pub(crate) last_reply: String,
    pub(crate) result_seen: bool,
    pub(crate) result_failed: bool,
    /// The session id announced so far: `init` carries none, the `result` carries it.
    pub(crate) session_id: Option<String>,
    /// The model of the `init` event, repeated when the `result` announces the session id.
    pub(crate) model: Option<String>,
    /// Tool calls reported and not yet answered, as (id, name), oldest first.
    pub(crate) open_tools: Vec<(String, String)>,
    pub(crate) tool_count: u64,
}

impl HermesTranslator {
    /// True once a successful result was reported: the exit code no longer decides.
    pub fn succeeded(&self) -> bool {
        self.result_seen && !self.result_failed
    }

    /// True once a failed turn was reported, by the CLI or by its exit.
    pub fn failed(&self) -> bool {
        self.result_failed
    }
}
